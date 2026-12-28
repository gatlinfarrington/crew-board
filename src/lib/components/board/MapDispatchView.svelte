<script lang="ts">
	import 'leaflet/dist/leaflet.css';
	import L from 'leaflet';
	import { onDestroy, onMount } from 'svelte';
	import StatusPill from '#lib/components/StatusPill.svelte';
	import FieldSelect from '#lib/components/ui/FieldSelect.svelte';
	import { demo } from '#lib/stores/demo.svelte.ts';
	import type { Job } from '#lib/types/fsm.ts';
	import { googleMapsUrl } from '#lib/utils/browser.ts';
	import { formatCurrency, formatWindow } from '#lib/utils/format.ts';
	import { glideTrack } from '#lib/utils/motion.ts';
	import {
		coordsForProperty,
		fallbackCoordsForProperty,
		geocodeProperty,
		haversineMiles,
		SHOP_HQ,
		type LatLng
	} from '#lib/utils/geo.ts';
	import {
		ExternalLink,
		Home,
		MapPin,
		Maximize2,
		Navigation,
		Route,
		Sparkles,
		X
	} from '@lucide/svelte';

	let {
		jobs,
		totalUnassigned,
		hasFilter = false,
		onAutoAssign
	}: {
		jobs: Job[];
		totalUnassigned: number;
		hasFilter?: boolean;
		onAutoAssign: () => void;
	} = $props();

	type MapStyleMode = 'clean' | 'streets';

	let crewFilter = $state<'all' | 'unassigned' | string>('all');
	let showRoutes = $state(true);
	let mapStyle = $state<MapStyleMode>('clean');
	let selectedJobId = $state<string | null>(null);
	let geocodedByPropId = $state<Record<string, LatLng>>({});

	let mapEl: HTMLDivElement;
	let mapReady = $state(false);
	let map: L.Map | null = null;
	let cleanBaseGroup: L.LayerGroup | null = null;
	let streetsBaseLayer: L.TileLayer | null = null;
	let routeLayer: L.LayerGroup | null = null;
	let markerLayer: L.LayerGroup | null = null;
	let lastAutoFitKey = '';

	// Geocode any newly entered properties that don't have saved coordinates yet
	$effect(() => {
		for (const job of jobs) {
			const prop = demo.getProperty(job.propertyId);
			if (!prop || coordsForProperty(prop) || geocodedByPropId[prop.id]) continue;
			void geocodeProperty(prop).then((coords) => {
				if (coords) {
					geocodedByPropId = { ...geocodedByPropId, [prop.id]: coords };
				}
			});
		}
	});

	let stopIndexByJobId = $derived.by(() => {
		const mapIdx = new Map<string, number>();
		const counts = new Map<string, number>();
		for (const job of jobs) {
			if (!job.crewId) continue;
			const next = (counts.get(job.crewId) ?? 0) + 1;
			counts.set(job.crewId, next);
			mapIdx.set(job.id, next);
		}
		return mapIdx;
	});

	let pins = $derived.by(() => {
		const seenProp = new Map<string, number>();
		return jobs.map((job) => {
			const property = demo.getProperty(job.propertyId);
			const crew = demo.getCrew(job.crewId);
			const baseCoords =
				coordsForProperty(property) ??
				(property ? geocodedByPropId[property.id] : undefined) ??
				fallbackCoordsForProperty(property);
			// Small offset if two jobs share the exact same street address on the same day
			const dupIdx = seenProp.get(job.propertyId) ?? 0;
			seenProp.set(job.propertyId, dupIdx + 1);
			const coords: LatLng =
				dupIdx === 0
					? baseCoords
					: {
							lat: baseCoords.lat + Math.sin(dupIdx * 2.1) * 0.0022,
							lng: baseCoords.lng + Math.cos(dupIdx * 2.1) * 0.0026
						};
			return {
				job,
				property,
				crew,
				coords,
				stopNumber: stopIndexByJobId.get(job.id) ?? null,
				isUnassigned: !job.crewId
			};
		});
	});

	let unassignedPins = $derived(pins.filter((p) => p.isUnassigned));

	function isPinVisible(pin: (typeof pins)[number]): boolean {
		if (crewFilter === 'all') return true;
		if (crewFilter === 'unassigned') return pin.isUnassigned;
		return pin.job.crewId === crewFilter;
	}

	let visiblePins = $derived(pins.filter((p) => isPinVisible(p)));

	let crewSummaries = $derived.by(() => {
		return demo.crews.map((crew) => {
			const crewPins = pins
				.filter((p) => p.job.crewId === crew.id)
				.sort((a, b) => a.job.startHour - b.job.startHour);
			let miles = 0;
			if (crewPins.length > 0) {
				miles += haversineMiles(SHOP_HQ, crewPins[0]!.coords);
				for (let i = 1; i < crewPins.length; i += 1) {
					miles += haversineMiles(crewPins[i - 1]!.coords, crewPins[i]!.coords);
				}
			}
			return {
				crew,
				shortName: crew.name.split(' (')[0] ?? crew.name,
				pins: crewPins,
				miles: Math.round(miles)
			};
		});
	});

	let selectedPin = $derived(pins.find((p) => p.job.id === selectedJobId) ?? null);

	$effect(() => {
		if (selectedJobId && !pins.some((p) => p.job.id === selectedJobId)) {
			selectedJobId = null;
		}
	});

	let assignCrewOptions = $derived.by(() => {
		const targetCoords: LatLng | null = selectedPin?.coords ?? null;
		const options = demo.crews.map((crew) => {
			const crewStops = pins.filter(
				(p) => p.job.crewId === crew.id && p.job.id !== selectedPin?.job.id
			);
			let detail = `${crewStops.length} ${crewStops.length === 1 ? 'stop' : 'stops'} today`;
			let nearest = Number.POSITIVE_INFINITY;
			if (targetCoords && crewStops.length > 0) {
				for (const s of crewStops) {
					const d = haversineMiles(targetCoords, s.coords);
					if (d < nearest) nearest = d;
				}
				detail = `${nearest.toFixed(1)} mi from nearest stop · ${crewStops.length} ${crewStops.length === 1 ? 'stop' : 'stops'}`;
			} else if (targetCoords) {
				nearest = haversineMiles(targetCoords, SHOP_HQ);
				detail = `Open schedule · ${nearest.toFixed(1)} mi from yard`;
			}
			return { value: crew.id as string | null, label: crew.name, detail, nearest };
		});

		options.sort((a, b) => a.nearest - b.nearest);
		return [
			{ value: null as string | null, label: 'Unassigned', detail: 'Keep in dispatch queue' },
			...options.map(({ value, label, detail }) => ({ value, label, detail }))
		];
	});

	function statusDotClass(status: Job['status']): string {
		if (status === 'done') return 'cb-map-pin-dot-done';
		if (status === 'in_progress') return 'cb-map-pin-dot-progress';
		if (status === 'needs_attention') return 'cb-map-pin-dot-alert';
		return 'cb-map-pin-dot-scheduled';
	}

	function escapeHtml(text: string): string {
		return text
			.replaceAll('&', '&amp;')
			.replaceAll('<', '&lt;')
			.replaceAll('>', '&gt;')
			.replaceAll('"', '&quot;');
	}

	function applyTileLayers(mode: MapStyleMode) {
		if (!map || !cleanBaseGroup || !streetsBaseLayer) return;
		if (mode === 'clean') {
			if (map.hasLayer(streetsBaseLayer)) map.removeLayer(streetsBaseLayer);
			if (!map.hasLayer(cleanBaseGroup)) cleanBaseGroup.addTo(map);
		} else {
			if (map.hasLayer(cleanBaseGroup)) map.removeLayer(cleanBaseGroup);
			if (!map.hasLayer(streetsBaseLayer)) streetsBaseLayer.addTo(map);
		}
	}

	function fitVisibleBounds(animate = true) {
		if (!map) return;
		const targets = visiblePins.length > 0 ? visiblePins.map((p) => p.coords) : [SHOP_HQ];
		if (targets.length === 1) {
			const only = targets[0]!;
			map.setView([only.lat, only.lng], 13.5, { animate });
			return;
		}
		const bounds = L.latLngBounds(targets.map((c) => [c.lat, c.lng] as [number, number]));
		map.fitBounds(bounds, {
			paddingTopLeft: [46, 54],
			paddingBottomRight: [46, 54],
			maxZoom: 14.5,
			animate
		});
	}

	function focusPin(jobId: string, pan = true) {
		selectedJobId = jobId;
		if (!pan || !map) return;
		const target = pins.find((p) => p.job.id === jobId);
		if (!target) return;
		map.panTo([target.coords.lat, target.coords.lng], { animate: true, duration: 0.35 });
	}

	function zoomIn() {
		map?.zoomIn();
	}

	function zoomOut() {
		map?.zoomOut();
	}

	onMount(() => {
		const instance = L.map(mapEl, {
			center: [SHOP_HQ.lat, SHOP_HQ.lng],
			zoom: 11,
			zoomSnap: 0.25,
			zoomDelta: 0.5,
			zoomControl: false,
			attributionControl: false,
			scrollWheelZoom: true
		});

		L.control
			.attribution({
				prefix: 'Leaflet',
				position: 'bottomright'
			})
			.addTo(instance);

		cleanBaseGroup = L.layerGroup([
			L.tileLayer(
				'https://server.arcgisonline.com/ArcGIS/rest/services/Canvas/World_Light_Gray_Base/MapServer/tile/{z}/{y}/{x}',
				{
					attribution: 'Tiles &copy; Esri',
					maxNativeZoom: 16,
					maxZoom: 18,
					zIndex: 1
				}
			),
			L.tileLayer(
				'https://server.arcgisonline.com/ArcGIS/rest/services/Canvas/World_Light_Gray_Reference/MapServer/tile/{z}/{y}/{x}',
				{
					maxNativeZoom: 16,
					maxZoom: 18,
					zIndex: 2
				}
			)
		]);

		streetsBaseLayer = L.tileLayer(
			'https://server.arcgisonline.com/ArcGIS/rest/services/World_Street_Map/MapServer/tile/{z}/{y}/{x}',
			{
				attribution: 'Tiles &copy; Esri &mdash; OpenStreetMap contributors',
				maxZoom: 19,
				zIndex: 1
			}
		);

		routeLayer = L.layerGroup().addTo(instance);
		markerLayer = L.layerGroup().addTo(instance);

		L.marker([SHOP_HQ.lat, SHOP_HQ.lng], {
			interactive: true,
			zIndexOffset: -50,
			icon: L.divIcon({
				className: 'cb-map-pin-wrapper',
				iconSize: [30, 30],
				iconAnchor: [15, 15],
				html: `<div class="cb-map-pin-hq" title="${escapeHtml(demo.settings.shopName)} — ${SHOP_HQ.label}">HQ</div>`
			})
		})
			.bindTooltip(
				`<span class="cb-map-tooltip-eyebrow">Shop Yard</span><span class="cb-map-tooltip-street">${escapeHtml(demo.settings.shopName)}</span><span class="cb-map-tooltip-title">${SHOP_HQ.address}</span>`,
				{
					direction: 'top',
					offset: [0, -16],
					className: 'cb-map-tooltip'
				}
			)
			.addTo(instance);

		map = instance;
		mapReady = true;

		requestAnimationFrame(() => {
			instance.invalidateSize();
			fitVisibleBounds(false);
		});
	});

	onDestroy(() => {
		mapReady = false;
		map?.remove();
		map = null;
		cleanBaseGroup = null;
		streetsBaseLayer = null;
		routeLayer = null;
		markerLayer = null;
	});

	// Switch basemap tiles reactively when Clean / Streets mode changes
	$effect(() => {
		if (!mapReady) return;
		applyTileLayers(mapStyle);
	});

	// Sync markers, route polylines, and automatic fitBounds whenever schedule state updates
	$effect(() => {
		if (!mapReady || !map || !routeLayer || !markerLayer) return;

		const currentPins = pins;
		const currentVisible = visiblePins;
		const currentSummaries = crewSummaries;
		const currentSelected = selectedJobId;
		const currentFilter = crewFilter;
		const routesOn = showRoutes;

		routeLayer.clearLayers();
		markerLayer.clearLayers();

		if (routesOn) {
			for (const summary of currentSummaries) {
				if (summary.pins.length < 2) continue;
				if (currentFilter !== 'all' && currentFilter !== summary.crew.id) continue;
				const latLngs = summary.pins.map((p) => [p.coords.lat, p.coords.lng] as [number, number]);
				L.polyline(latLngs, {
					color: 'white',
					weight: 6,
					opacity: 0.9,
					lineCap: 'round',
					lineJoin: 'round',
					interactive: false
				}).addTo(routeLayer);
				L.polyline(latLngs, {
					color: summary.crew.colorAccent,
					weight: 3,
					opacity: currentFilter === summary.crew.id ? 0.95 : 0.82,
					dashArray: '7 6',
					lineCap: 'round',
					lineJoin: 'round',
					interactive: false
				}).addTo(routeLayer);
			}
		}

		for (const pin of currentPins) {
			const visible = isPinVisible(pin);
			const isSelected = currentSelected === pin.job.id;
			const street = pin.property?.street ?? pin.job.title;
			const city = pin.property?.city ? `, ${pin.property.city}` : '';
			const eyebrow = pin.isUnassigned
				? 'Unassigned task'
				: `${pin.crew?.name.split(' (')[0] ?? ''} · Stop ${pin.stopNumber}`;

			const html = pin.isUnassigned
				? `<div class="cb-map-pin-unassigned ${isSelected ? 'is-selected' : ''} ${!visible ? 'is-dimmed' : ''}"><span>?</span></div>`
				: `<div class="cb-map-pin-stop ${isSelected ? 'is-selected' : ''} ${!visible ? 'is-dimmed' : ''} ${pin.job.status === 'needs_attention' ? 'is-alert' : ''}" style="--pin-color: ${pin.crew?.colorAccent ?? 'var(--color-brand)'}">
						<span>${pin.stopNumber}</span>
						<i class="cb-map-pin-dot ${statusDotClass(pin.job.status)}"></i>
					</div>`;

			const marker = L.marker([pin.coords.lat, pin.coords.lng], {
				zIndexOffset: isSelected ? 1000 : pin.isUnassigned ? 500 : visible ? 200 : 0,
				icon: L.divIcon({
					className: 'cb-map-pin-wrapper',
					iconSize: pin.isUnassigned ? [36, 42] : [32, 32],
					iconAnchor: pin.isUnassigned ? [18, 38] : [16, 16],
					html
				})
			});

			marker.bindTooltip(
				`<span class="cb-map-tooltip-eyebrow">${escapeHtml(eyebrow)}</span><span class="cb-map-tooltip-street">${escapeHtml(street)}${escapeHtml(city)}</span><span class="cb-map-tooltip-title">${escapeHtml(pin.job.title)} · ${formatWindow(pin.job.startHour, pin.job.durationHours)}</span>`,
				{
					direction: 'top',
					offset: pin.isUnassigned ? [0, -36] : [0, -18],
					className: 'cb-map-tooltip'
				}
			);

			marker.on('click', () => {
				focusPin(pin.job.id, false);
			});

			marker.addTo(markerLayer);
		}

		// Auto-scale map bounds to cleanly fit all visible jobs for the selected day/filter
		const fitKey = `${demo.selectedDate}|${currentFilter}|${currentVisible
			.map((p) => `${p.job.id}:${p.coords.lat.toFixed(4)},${p.coords.lng.toFixed(4)}`)
			.join(';')}`;
		if (fitKey !== lastAutoFitKey) {
			lastAutoFitKey = fitKey;
			fitVisibleBounds(true);
		}
	});
</script>

<div class="space-y-3">
	<!-- Crew Filter & Map Controls Strip -->
	<div class="cb-card flex flex-wrap items-center justify-between gap-2.5 px-3.5 py-2.5">
		<div class="flex flex-wrap items-center gap-1.5" role="group" aria-label="Filter map by crew">
			<button
				type="button"
				aria-pressed={crewFilter === 'all'}
				onclick={() => (crewFilter = 'all')}
				class="inline-flex min-h-9 cursor-pointer items-center gap-1.5 rounded-full px-3 py-1 text-sm font-semibold transition-colors {crewFilter === 'all'
					? 'bg-ink text-white'
					: 'bg-bg text-ink hover:bg-brand-soft hover:text-brand'}"
			>
				<span>All stops</span>
				<span
					class="rounded-full px-1.5 text-xs tabular-nums {crewFilter === 'all'
						? 'bg-white/20 text-white'
						: 'bg-surface text-muted'}"
				>
					{pins.length}
				</span>
			</button>

			<button
				type="button"
				aria-pressed={crewFilter === 'unassigned'}
				onclick={() => (crewFilter = 'unassigned')}
				class="inline-flex min-h-9 cursor-pointer items-center gap-1.5 rounded-full border px-3 py-1 text-sm font-semibold transition-colors {crewFilter === 'unassigned'
					? 'border-brand bg-brand text-white'
					: 'border-brand-border bg-brand-soft text-brand hover:bg-brand hover:text-white'}"
			>
				<span class="size-2 rounded-full {crewFilter === 'unassigned' ? 'bg-white' : 'bg-brand'}"></span>
				<span>Unassigned</span>
				<span class="tabular-nums">({unassignedPins.length})</span>
			</button>

			{#each crewSummaries as summary (summary.crew.id)}
				{const active = $derived(crewFilter === summary.crew.id)}
				<button
					type="button"
					aria-pressed={active}
					onclick={() => (crewFilter = active ? 'all' : summary.crew.id)}
					class="inline-flex min-h-9 cursor-pointer items-center gap-1.5 rounded-full border px-3 py-1 text-sm font-semibold transition-colors {active
						? 'border-ink bg-ink text-white'
						: 'border-border bg-surface text-ink hover:border-brand-border hover:bg-brand-soft/60'}"
				>
					<span
						class="size-2.5 shrink-0 rounded-full"
						style:background-color={summary.crew.colorAccent}
					></span>
					<span>{summary.shortName}</span>
					<span class="text-xs tabular-nums {active ? 'text-white/75' : 'text-muted'}">
						{summary.pins.length}
					</span>
				</button>
			{/each}
		</div>

		<div class="flex flex-wrap items-center gap-2">
			<div
				{@attach glideTrack}
				class="cb-segmented cb-glide-track !p-0.5"
				role="group"
				aria-label="Map style"
			>
				<button
					type="button"
					aria-pressed={mapStyle === 'clean'}
					onclick={() => (mapStyle = 'clean')}
					class="min-h-8 cursor-pointer rounded-lg px-2.5 py-1 text-xs font-semibold transition-colors {mapStyle === 'clean'
						? 'bg-surface text-brand shadow-2xs'
						: 'text-muted hover:text-ink'}"
				>
					Clean
				</button>
				<button
					type="button"
					aria-pressed={mapStyle === 'streets'}
					onclick={() => (mapStyle = 'streets')}
					class="min-h-8 cursor-pointer rounded-lg px-2.5 py-1 text-xs font-semibold transition-colors {mapStyle === 'streets'
						? 'bg-surface text-brand shadow-2xs'
						: 'text-muted hover:text-ink'}"
				>
					Streets
				</button>
			</div>

			<button
				type="button"
				aria-pressed={showRoutes}
				onclick={() => (showRoutes = !showRoutes)}
				class="inline-flex min-h-9 cursor-pointer items-center gap-1.5 rounded-full border px-3 py-1 text-sm font-semibold transition-colors {showRoutes
					? 'border-brand-border bg-brand-soft text-brand'
					: 'border-border bg-surface text-muted hover:text-ink'}"
			>
				<Route class="size-4" aria-hidden="true" />
				<span>Crew routes</span>
			</button>

			<button
				type="button"
				onclick={() => fitVisibleBounds(true)}
				class="inline-flex min-h-9 cursor-pointer items-center gap-1.5 rounded-full border border-border bg-surface px-3 py-1 text-sm font-semibold text-ink hover:border-brand-border hover:bg-brand-soft hover:text-brand"
			>
				<Maximize2 class="size-3.5" aria-hidden="true" />
				<span>Fit all</span>
			</button>
		</div>
	</div>

	<!-- Split Layout: Left Dispatch List + Right Branded Leaflet Street Map -->
	<div class="grid grid-cols-1 gap-4 lg:grid-cols-[316px_minmax(0,1fr)]">
		<!-- Left Rail: Unassigned Tasks + Scheduled Stops -->
		<aside class="cb-card flex max-h-[660px] flex-col overflow-hidden">
			{#if crewFilter === 'all' || crewFilter === 'unassigned'}
				<div class="border-b border-brand-border bg-brand-soft/55 p-3">
					<div class="flex items-center justify-between gap-2">
						<div class="flex items-center gap-2">
							<h2 class="text-sm font-bold text-brand">Unassigned tasks</h2>
							<span class="rounded-full bg-brand px-2 py-0.5 text-xs font-bold text-white tabular-nums">
								{unassignedPins.length}
							</span>
						</div>
						{#if totalUnassigned > 0 && demo.features.autoAssign}
							<button
								type="button"
								onclick={onAutoAssign}
								class="inline-flex cursor-pointer items-center gap-1 rounded-lg bg-brand px-2.5 py-1 text-xs font-semibold text-white hover:bg-brand-hover"
							>
								<Sparkles class="size-3" aria-hidden="true" />
								<span>Auto-assign{hasFilter ? ' all' : ''}</span>
							</button>
						{/if}
					</div>

					{#if unassignedPins.length === 0}
						<p class="mt-2 text-xs text-muted">All jobs for this day are assigned.</p>
					{:else}
						<div class="mt-2 space-y-1.5">
							{#each unassignedPins as pin (pin.job.id)}
								{const selected = $derived(selectedJobId === pin.job.id)}
								<button
									type="button"
									onclick={() => focusPin(pin.job.id)}
									class="flex w-full cursor-pointer items-start gap-2.5 rounded-xl border p-2.5 text-left transition-colors {selected
										? 'border-brand bg-surface ring-2 ring-brand/20'
										: 'border-brand-border/80 bg-surface hover:border-brand'}"
								>
									<span
										class="mt-0.5 flex size-6 shrink-0 items-center justify-center rounded-full bg-brand text-xs font-bold text-white"
									>
										?
									</span>
									<div class="min-w-0 flex-1">
										<p class="truncate text-sm font-bold text-ink">{pin.job.title}</p>
										<p class="truncate text-xs text-muted">
											{pin.property?.street}, {pin.property?.city}
										</p>
										<div class="mt-1 flex items-center justify-between text-xs">
											<span class="font-medium text-brand tabular-nums">
												{formatWindow(pin.job.startHour, pin.job.durationHours)}
											</span>
											<span class="font-semibold text-ink tabular-nums">
												{formatCurrency(pin.job.amount)}
											</span>
										</div>
									</div>
								</button>
							{/each}
						</div>
					{/if}
				</div>
			{/if}

			<div class="min-h-0 flex-1 space-y-3 overflow-y-auto p-3">
				{#each crewSummaries as summary (summary.crew.id)}
					{#if crewFilter === 'all' || crewFilter === summary.crew.id}
						<div>
							<div class="mb-1.5 flex items-center justify-between gap-2 px-1">
								<div class="flex items-center gap-1.5">
									<span
										class="size-2.5 rounded-full"
										style:background-color={summary.crew.colorAccent}
									></span>
									<h3 class="text-xs font-bold tracking-wide text-ink uppercase">
										{summary.crew.name}
									</h3>
								</div>
								<span class="text-xs font-medium text-muted tabular-nums">
									{summary.pins.length} {summary.pins.length === 1 ? 'stop' : 'stops'}{#if summary.miles > 0} · ~{summary.miles} mi{/if}
								</span>
							</div>

							{#if summary.pins.length === 0}
								<p class="rounded-lg bg-bg px-2.5 py-2 text-xs text-muted">No stops scheduled</p>
							{:else}
								<div class="space-y-1.5">
									{#each summary.pins as pin (pin.job.id)}
										{const selected = $derived(selectedJobId === pin.job.id)}
										<button
											type="button"
											onclick={() => focusPin(pin.job.id)}
											class="flex w-full cursor-pointer items-start gap-2.5 rounded-xl border p-2 text-left transition-colors {selected
												? 'border-brand bg-brand-soft/45 ring-1 ring-brand/25'
												: 'border-border bg-surface hover:border-brand-border hover:bg-bg/60'}"
										>
											<span
												class="mt-0.5 flex size-6 shrink-0 items-center justify-center rounded-full text-xs font-bold text-white tabular-nums"
												style:background-color={summary.crew.colorAccent}
											>
												{pin.stopNumber}
											</span>
											<div class="min-w-0 flex-1">
												<p class="truncate text-sm font-semibold text-ink">{pin.job.title}</p>
												<p class="truncate text-xs text-muted">
													{pin.property?.street}, {pin.property?.city}
												</p>
												<div class="mt-0.5 flex items-center justify-between gap-2 text-xs">
													<span class="text-muted tabular-nums">
														{formatWindow(pin.job.startHour, pin.job.durationHours)}
													</span>
													<StatusPill status={pin.job.status} compact />
												</div>
											</div>
										</button>
									{/each}
								</div>
							{/if}
						</div>
					{/if}
				{/each}
			</div>
		</aside>

		<!-- Right Panel: Branded Leaflet Map Shell -->
		<div class="cb-map-shell min-h-[540px] lg:min-h-[660px]" data-map-style={mapStyle}>
			<div
				bind:this={mapEl}
				class="cb-map-canvas h-full min-h-[540px] w-full lg:min-h-[660px]"
				aria-label="Live street map of today's scheduled jobs and unassigned tasks"
			></div>

			<!-- Top-Left Region HUD -->
			<div class="cb-map-hud pointer-events-none absolute top-3 left-3 z-[1050] px-3 py-1.5">
				<p class="text-xs font-bold text-ink">{demo.settings.cityRegion}</p>
				<p class="text-[11px] text-muted tabular-nums">
					{visiblePins.length} shown · {unassignedPins.length} unassigned
				</p>
			</div>

			<!-- Top-Right Branded Zoom Controls -->
			<div class="cb-map-zoom-stack absolute top-3 right-3 z-[1050]" role="group" aria-label="Map zoom controls">
				<button type="button" onclick={zoomIn} aria-label="Zoom in" class="cb-map-zoom-btn">+</button>
				<button type="button" onclick={zoomOut} aria-label="Zoom out" class="cb-map-zoom-btn">&minus;</button>
			</div>

			<!-- Selected Job Dispatch Card (Bottom-Left) -->
			{#if selectedPin}
				<div
					class="absolute right-3 bottom-8 left-3 z-[1100] rounded-2xl border border-border bg-surface p-4 shadow-xl sm:right-auto sm:bottom-3 sm:w-[364px]"
				>
					<div class="flex items-start justify-between gap-2">
						<div class="min-w-0">
							<div class="flex flex-wrap items-center gap-2 text-xs font-bold">
								<span class="text-brand">{selectedPin.job.jobNumber}</span>
								<span class="text-muted tabular-nums">
									{formatWindow(selectedPin.job.startHour, selectedPin.job.durationHours)}
								</span>
								<StatusPill status={selectedPin.job.status} compact />
							</div>
							<h3 class="mt-1 text-base leading-snug font-bold text-ink">
								{selectedPin.job.title}
							</h3>
						</div>
						<button
							type="button"
							onclick={() => (selectedJobId = null)}
							aria-label="Close job card"
							class="inline-flex size-8 shrink-0 cursor-pointer items-center justify-center rounded-lg text-muted hover:bg-bg hover:text-ink"
						>
							<X class="size-4" />
						</button>
					</div>

					{#if selectedPin.property}
						<div class="mt-2 space-y-0.5 text-sm text-muted">
							<p class="flex items-center gap-1.5 font-medium text-ink">
								<MapPin class="size-3.5 shrink-0 text-brand" />
								<span class="truncate">
									{selectedPin.property.street}, {selectedPin.property.city}
								</span>
							</p>
							<p class="flex items-center justify-between text-xs">
								<span class="truncate">{selectedPin.property.customerName}</span>
								<strong class="text-ink tabular-nums">{formatCurrency(selectedPin.job.amount)}</strong>
							</p>
							{#if selectedPin.property.gateCode}
								<p class="text-xs">
									<strong class="text-ink">Gate:</strong> {selectedPin.property.gateCode}
								</p>
							{/if}
						</div>
					{/if}

					<div class="mt-3 border-t border-border pt-3">
						<FieldSelect
							label={selectedPin.isUnassigned
								? `Assign to nearest ${demo.termSingular.toLowerCase()}`
								: `Assigned ${demo.termSingular.toLowerCase()}`}
							value={selectedPin.job.crewId}
							options={assignCrewOptions}
							onChange={(nextCrewId) => {
								if (!selectedPin) return;
								demo.moveJob(selectedPin.job.id, nextCrewId, selectedPin.job.startHour);
							}}
						/>
					</div>

					<div class="mt-3 flex flex-wrap gap-2">
						<button
							type="button"
							onclick={() => selectedPin && demo.openJobDrawer(selectedPin.job.id)}
							class="cb-btn cb-btn-primary cb-btn-sm flex-1"
						>
							<ExternalLink class="size-3.5" />
							<span>Open work order</span>
						</button>
						{#if selectedPin.property}
							<a
								href={googleMapsUrl(
									selectedPin.property.street,
									selectedPin.property.city,
									selectedPin.property.state,
									selectedPin.property.zip
								)}
								target="_blank"
								rel="noopener noreferrer"
								class="cb-btn cb-btn-secondary cb-btn-sm"
							>
								<Navigation class="size-3.5 text-brand" />
								<span>Directions</span>
							</a>
						{/if}
					</div>
				</div>
			{/if}

			<!-- Compact Legend (Bottom-Right above attribution) -->
			<div
				class="cb-map-hud pointer-events-none absolute right-3 bottom-7 z-[1050] hidden items-center gap-3 px-3 py-1.5 text-xs font-medium text-muted sm:flex"
			>
				<span class="inline-flex items-center gap-1.5">
					<span class="flex size-4 items-center justify-center rounded-full bg-brand text-[10px] font-bold text-white">?</span>
					Unassigned
				</span>
				<span class="inline-flex items-center gap-1.5">
					<span class="flex size-4 items-center justify-center rounded-full bg-ink text-[9px] font-bold text-white">1</span>
					Scheduled stop
				</span>
				<span class="inline-flex items-center gap-1">
					<Home class="size-3.5 text-ink" />
					HQ
				</span>
			</div>
		</div>
	</div>
</div>
