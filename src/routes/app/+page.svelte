<script lang="ts">
	import { goto } from '$app/navigation';
	import Badge from '#lib/components/ui/Badge.svelte';
	import BrandMark from '#lib/components/ui/BrandMark.svelte';
	import FilterPills from '#lib/components/ui/FilterPills.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { BRAND } from '#lib/config/brand.ts';
	import { tenantThemeStyle } from '#lib/config/tenants.ts';
	import { auth } from '#lib/stores/auth.svelte.ts';
	import {
		isOfficeJob,
		live,
		type LiveCsvImportSummary,
		type LiveJobStatus
	} from '#lib/stores/live.svelte.ts';
	import type { BrandAccentId } from '#lib/types/fsm.ts';
	import { copyToClipboard } from '#lib/utils/browser.ts';
	import { formatCurrency, formatWindow } from '#lib/utils/format.ts';
	import {
		Calendar,
		CheckCircle2,
		ClipboardList,
		Copy,
		ExternalLink,
		Inbox,
		LogOut,
		Plus,
		Radio,
		RefreshCw,
		Settings,
		Sparkles,
		Trash2,
		Upload
	} from '@lucide/svelte';

	type WorkspaceTab = 'schedule' | 'customers' | 'requests' | 'crews' | 'settings';

	let activeTab = $state<WorkspaceTab>('schedule');
	let propertySearch = $state('');
	let newJobOpen = $state(false);
	let newPropertyOpen = $state(false);
	let csvImportOpen = $state(false);
	let newCrewOpen = $state(false);
	let newTimeOffOpen = $state(false);

	// New Job form state
	let jobTitle = $state('');
	let jobTradeTag = $state('General Contracting');
	let jobPropertyId = $state('');
	let jobCrewId = $state('');
	let jobStartHour = $state(9);
	let jobDurationHours = $state(2);
	let jobEstimatedDollars = $state(0);
	let jobOfficeNotes = $state('');
	let jobCrewNotes = $state('');
	let jobChecklistText = $state('Confirm access\nComplete service scope\nClean up site');

	// Move Job form state inside detail modal
	let moveCrewId = $state('');
	let moveDate = $state('');
	let moveStartHour = $state(9);
	let moveOverrideTimeOff = $state(false);
	let newNoteBody = $state('');

	// New Property form state
	let propStreet = $state('');
	let propCity = $state('Phoenix');
	let propState = $state('AZ');
	let propZip = $state('');
	let propCustomerName = $state('');
	let propPhone = $state('');
	let propEmail = $state('');
	let propGateCode = $state('');
	let propAccessNotes = $state('');

	// CSV Import state
	let csvText = $state(
		'street,city,state,zip,customer_name,phone,gate_code\n4120 E Camelback Rd,Phoenix,AZ,85018,Elena Vasquez,(480) 555-0188,#4821'
	);
	let csvSummary = $state<LiveCsvImportSummary | null>(null);

	// New Crew form state
	let crewName = $state('');
	let crewLead = $state('');
	let crewPhone = $state('');
	let crewTruck = $state('');
	let crewSpecialty = $state('');
	let crewSkills = $state('');

	// New Time-Off form state
	let offCrewId = $state('');
	let offDateStart = $state(live.selectedDate);
	let offDateEnd = $state(live.selectedDate);
	let offStartHour = $state(8);
	let offDurationHours = $state(4);
	let offReason = $state('');

	// Settings form state
	let settingsShopName = $state('');
	let settingsShopPhone = $state('');
	let settingsCityRegion = $state('');
	let settingsWorkStart = $state(7);
	let settingsWorkEnd = $state(18);
	let settingsTerminology = $state<'Crew' | 'Tech' | 'Truck'>('Crew');

	const STATUS_LABELS: Record<LiveJobStatus, string> = {
		scheduled: 'Scheduled',
		en_route: 'En route',
		in_progress: 'In progress',
		done: 'Done',
		completed: 'Completed',
		needs_attention: 'Needs attention',
		cancelled: 'Cancelled'
	};

	function statusTone(status: LiveJobStatus): 'blue' | 'amber' | 'green' | 'red' | 'neutral' {
		switch (status) {
			case 'scheduled':
				return 'blue';
			case 'en_route':
			case 'in_progress':
				return 'amber';
			case 'done':
			case 'completed':
				return 'green';
			case 'needs_attention':
				return 'red';
			default:
				return 'neutral';
		}
	}

	let themeStyle = $derived(
		tenantThemeStyle((auth.tenant?.brandAccent as BrandAccentId | undefined) ?? 'burgundy')
	);

	let officeTabs = $derived<Array<{ value: WorkspaceTab; label: string; count?: number }>>([
		{ value: 'schedule', label: 'Schedule', count: live.jobs.length },
		{ value: 'customers', label: 'Customers', count: live.propertiesTotal },
		{ value: 'requests', label: 'Requests', count: live.newRequestCount },
		{ value: 'crews', label: 'Crews & Time Off', count: live.crews.length },
		...(auth.isOwner ? [{ value: 'settings' as const, label: 'Settings' }] : [])
	]);

	$effect(() => {
		let active = true;
		const boot = async () => {
			const ok = auth.initialized ? auth.authenticated : await auth.refresh();
			if (!active) return;
			if (!ok) {
				await goto('/login');
				return;
			}
			await live.loadAll();
			if (active) live.connectSse();
		};
		void boot();

		return () => {
			active = false;
			live.disconnectSse();
		};
	});

	$effect(() => {
		if (auth.tenant) {
			settingsShopName = auth.tenant.shopName;
			settingsShopPhone = auth.tenant.shopPhone;
			settingsCityRegion = auth.tenant.cityRegion;
			settingsWorkStart = auth.tenant.workStartHour;
			settingsWorkEnd = auth.tenant.workEndHour;
			if (
				auth.tenant.terminology === 'Crew' ||
				auth.tenant.terminology === 'Tech' ||
				auth.tenant.terminology === 'Truck'
			) {
				settingsTerminology = auth.tenant.terminology;
			}
		}
	});

	$effect(() => {
		const detail = live.activeJobDetail;
		if (detail) {
			moveCrewId = detail.crewId ?? '';
			moveDate = detail.scheduledDate;
			moveStartHour = detail.startHour;
			moveOverrideTimeOff = false;
		}
	});

	async function handleSignOut() {
		live.disconnectSse();
		await auth.logout();
		await goto('/login');
	}

	async function handleCreateJob(e: SubmitEvent) {
		e.preventDefault();
		if (!jobPropertyId) return;
		const checklistItems = jobChecklistText
			.split('\n')
			.map((s) => s.trim())
			.filter(Boolean);
		const created = await live.createJob({
			title: jobTitle,
			tradeTag: jobTradeTag,
			propertyId: jobPropertyId,
			crewId: jobCrewId || null,
			scheduledDate: live.selectedDate,
			startHour: Number(jobStartHour),
			durationHours: Number(jobDurationHours),
			estimatedCents: Math.round(Number(jobEstimatedDollars) * 100),
			officeNotes: jobOfficeNotes,
			crewNotes: jobCrewNotes,
			checklistItems
		});
		if (created) {
			newJobOpen = false;
			jobTitle = '';
			jobEstimatedDollars = 0;
			jobOfficeNotes = '';
			jobCrewNotes = '';
		}
	}

	async function handleMoveJob(e: SubmitEvent) {
		e.preventDefault();
		const detail = live.activeJobDetail;
		if (!detail) return;
		await live.moveJob(detail.id, {
			crewId: moveCrewId || null,
			scheduledDate: moveDate,
			startHour: Number(moveStartHour),
			expectedVersion: detail.version,
			overrideTimeOff: moveOverrideTimeOff
		});
	}

	async function handleAddNote(e: SubmitEvent) {
		e.preventDefault();
		const detail = live.activeJobDetail;
		if (!detail || !newNoteBody.trim()) return;
		const ok = await live.addFieldNote(detail.id, newNoteBody);
		if (ok) newNoteBody = '';
	}

	async function handleCreateProperty(e: SubmitEvent) {
		e.preventDefault();
		const created = await live.createProperty({
			street: propStreet,
			city: propCity,
			state: propState,
			zip: propZip,
			customerName: propCustomerName,
			customerPhone: propPhone,
			customerEmail: propEmail,
			gateCode: propGateCode,
			accessNotes: propAccessNotes
		});
		if (created) {
			newPropertyOpen = false;
			propStreet = '';
			propCustomerName = '';
			propPhone = '';
			propEmail = '';
			propGateCode = '';
			propAccessNotes = '';
		}
	}

	async function handleImportCsv(e: SubmitEvent) {
		e.preventDefault();
		csvSummary = await live.importCustomersCsv(csvText);
	}

	async function handleCreateCrew(e: SubmitEvent) {
		e.preventDefault();
		const skills = crewSkills
			.split(',')
			.map((s) => s.trim())
			.filter(Boolean);
		const created = await live.createCrew({
			name: crewName,
			leadName: crewLead,
			phone: crewPhone,
			truckNumber: crewTruck,
			specialty: crewSpecialty,
			skills
		});
		if (created) {
			newCrewOpen = false;
			crewName = '';
			crewLead = '';
			crewPhone = '';
			crewTruck = '';
			crewSpecialty = '';
			crewSkills = '';
		}
	}

	async function handleCreateTimeOff(e: SubmitEvent) {
		e.preventDefault();
		if (!offCrewId) return;
		const created = await live.createTimeOff({
			crewId: offCrewId,
			dateStart: offDateStart,
			dateEnd: offDateEnd,
			startHour: Number(offStartHour),
			durationHours: Number(offDurationHours),
			reason: offReason
		});
		if (created) {
			newTimeOffOpen = false;
			offReason = '';
		}
	}

	async function handleSaveSettings(e: SubmitEvent) {
		e.preventDefault();
		await live.updateSettings({
			shopName: settingsShopName,
			shopPhone: settingsShopPhone,
			cityRegion: settingsCityRegion,
			workStartHour: Number(settingsWorkStart),
			workEndHour: Number(settingsWorkEnd),
			terminology: settingsTerminology
		});
	}

	async function copyTrackingLink(token: string) {
		const slug = auth.tenant?.subdomain ?? auth.tenantSlug;
		const url = `${window.location.origin}/status/${token}?tenant=${encodeURIComponent(slug)}`;
		const ok = await copyToClipboard(url);
		if (ok) live.showBanner('Copied customer live status link');
	}
</script>

<svelte:head>
	<title>{auth.tenant?.shopName ?? BRAND.name} — Live Workspace</title>
</svelte:head>

<div class="min-h-screen bg-bg text-ink" style={themeStyle}>
	<header class="sticky top-0 z-30 mx-auto bg-bg px-3 pt-3 pb-2 sm:px-6 sm:pt-4">
		<div class="cb-nav-shell mx-auto flex max-w-[1400px] flex-wrap items-center justify-between gap-3 px-4 py-2.5 sm:px-6">
			<div class="flex min-w-0 items-center gap-3">
				<BrandMark compact />
				{#if auth.tenant?.shopName}
					<span class="hidden truncate text-sm font-semibold text-muted md:inline">
						{auth.tenant.shopName}
					</span>
				{/if}
				<Badge tone={live.sseConnected ? 'green' : 'amber'} compact>
					<Radio class="mr-1 inline size-3" aria-hidden="true" />
					{live.sseConnected ? 'Live SSE' : 'Connecting…'}
				</Badge>
			</div>

			<div class="flex flex-wrap items-center gap-2">
				{#if auth.user}
					<span class="hidden text-sm text-muted sm:inline">
						<strong class="text-ink">{auth.user.fullName}</strong> · {auth.user.role.replace('_', ' ')}
					</span>
				{/if}
				<a
					href="/request?live=1&tenant={encodeURIComponent(auth.tenant?.subdomain ?? auth.tenantSlug)}"
					target="_blank"
					rel="noopener noreferrer"
					class="cb-btn cb-btn-subtle cb-btn-sm"
				>
					<ExternalLink class="size-3.5" aria-hidden="true" />
					<span>Public request form</span>
				</a>
				<a href="/demo/board" class="cb-btn cb-btn-subtle cb-btn-sm">
					<span>Offline demo</span>
				</a>
				<button type="button" onclick={handleSignOut} class="cb-btn cb-btn-secondary cb-btn-sm">
					<LogOut class="size-3.5" aria-hidden="true" />
					<span>Sign out</span>
				</button>
			</div>
		</div>
	</header>

	<main class="mx-auto max-w-[1400px] px-3 pt-2 pb-16 sm:px-6">
		{#if live.bannerMessage}
			<div
				role="status"
				class="mb-4 flex items-center justify-between rounded-xl border px-4 py-2.5 text-sm font-semibold {live.bannerTone === 'error'
					? 'border-danger/30 bg-danger/10 text-danger'
					: live.bannerTone === 'warning'
						? 'border-amber-300 bg-amber-50 text-amber-900'
						: 'border-emerald-300 bg-emerald-50 text-emerald-900'}"
			>
				<span>{live.bannerMessage}</span>
			</div>
		{/if}

		{#if !auth.authenticated}
			<div class="cb-card mx-auto mt-10 max-w-md p-8 text-center">
				<p class="text-muted">Checking your session…</p>
			</div>
		{:else if !auth.isOffice}
			<!-- Field Crew Role View (strictly zero financial fields) -->
			<section class="cb-card p-5 sm:p-6">
				<div class="flex flex-wrap items-center justify-between gap-3 border-b border-border pb-4">
					<div>
						<p class="cb-eyebrow">Field crew view</p>
						<h1 class="mt-0.5 text-2xl font-bold text-ink">Today’s assigned stops</h1>
					</div>
					<div class="flex items-center gap-2">
						<input
							type="date"
							value={live.selectedDate}
							onchange={(e) => void live.setDate(e.currentTarget.value)}
							aria-label="Select schedule date"
							class="cb-input w-auto"
						/>
						<button type="button" onclick={() => void live.loadAll()} class="cb-btn cb-btn-secondary">
							<RefreshCw class="size-4" aria-hidden="true" />
							<span>Refresh</span>
						</button>
					</div>
				</div>

				{#if live.jobs.length === 0}
					<p class="py-10 text-center text-muted">No stops assigned for {live.selectedDate}.</p>
				{:else}
					<div class="mt-4 grid gap-3 md:grid-cols-2">
						{#each live.jobs as job (job.id)}
							{const prop = $derived(live.propertiesById.get(job.propertyId))}
							<article class="cb-card-muted flex flex-col justify-between gap-3 p-4">
								<div>
									<div class="flex items-center justify-between gap-2">
										<span class="text-sm font-bold text-brand">{job.jobNumber}</span>
										<Badge tone={statusTone(job.status)} compact>{STATUS_LABELS[job.status]}</Badge>
									</div>
									<h2 class="mt-1 text-lg font-bold text-ink">{job.title}</h2>
									<p class="mt-1 text-sm text-muted">
										{formatWindow(job.startHour, job.durationHours)}
										{#if prop}· {prop.street}, {prop.city}{/if}
									</p>
									{#if prop?.gateCode}
										<p class="mt-1 text-sm font-semibold text-ink">Gate: {prop.gateCode}</p>
									{/if}
								</div>
								<div class="flex flex-wrap gap-2">
									<button
										type="button"
										onclick={() => void live.openJobDetail(job.id)}
										class="cb-btn cb-btn-secondary cb-btn-sm"
									>
										<ClipboardList class="size-4" aria-hidden="true" />
										<span>Checklist & notes</span>
									</button>
									{#if job.status === 'scheduled'}
										<button
											type="button"
											onclick={() => void live.updateJobStatus(job.id, 'en_route')}
											class="cb-btn cb-btn-primary cb-btn-sm"
										>
											<span>Mark en route</span>
										</button>
									{:else if job.status === 'en_route'}
										<button
											type="button"
											onclick={() => void live.updateJobStatus(job.id, 'in_progress')}
											class="cb-btn cb-btn-primary cb-btn-sm"
										>
											<span>Start job</span>
										</button>
									{:else if job.status === 'in_progress'}
										<button
											type="button"
											onclick={() => void live.updateJobStatus(job.id, 'completed')}
											class="cb-btn cb-btn-primary cb-btn-sm"
										>
											<CheckCircle2 class="size-4" aria-hidden="true" />
											<span>Complete job</span>
										</button>
									{/if}
								</div>
							</article>
						{/each}
					</div>
				{/if}
			</section>
		{:else}
			<!-- Office Dispatch Workspace -->
			<div class="mb-4 flex flex-wrap items-center justify-between gap-3">
				<FilterPills options={officeTabs} bind:value={activeTab} />
				<button type="button" onclick={() => void live.loadAll()} class="cb-btn cb-btn-subtle cb-btn-sm">
					<RefreshCw class="size-3.5" aria-hidden="true" />
					<span>Sync now</span>
				</button>
			</div>

			{#if activeTab === 'schedule'}
				<section class="cb-card p-5 sm:p-6">
					<div class="flex flex-wrap items-center justify-between gap-3 border-b border-border pb-4">
						<div>
							<p class="cb-eyebrow">Live dispatch board</p>
							<h1 class="mt-0.5 text-2xl font-bold text-ink">Schedule for {live.selectedDate}</h1>
						</div>
						<div class="flex flex-wrap items-center gap-2">
							<input
								type="date"
								value={live.selectedDate}
								onchange={(e) => void live.setDate(e.currentTarget.value)}
								aria-label="Dispatch date"
								class="cb-input w-auto"
							/>
							<button
								type="button"
								onclick={() => void live.autoAssignForDate()}
								class="cb-btn cb-btn-secondary"
							>
								<Sparkles class="size-4 text-brand" aria-hidden="true" />
								<span>Auto-assign day</span>
							</button>
							<button
								type="button"
								onclick={() => {
									jobPropertyId = live.properties[0]?.id ?? '';
									newJobOpen = true;
								}}
								class="cb-btn cb-btn-primary"
							>
								<Plus class="size-4" aria-hidden="true" />
								<span>New job</span>
							</button>
						</div>
					</div>

					{#if live.jobs.length === 0}
						<div class="py-12 text-center">
							<Calendar class="mx-auto size-8 text-muted" aria-hidden="true" />
							<p class="mt-2 font-semibold text-ink">No work orders scheduled for {live.selectedDate}</p>
							<p class="mt-1 text-sm text-muted">
								Create a property and add a work order, or schedule an incoming customer request.
							</p>
						</div>
					{:else}
						<div class="mt-4 overflow-x-auto">
							<table class="w-full min-w-[760px] text-left text-sm">
								<thead>
									<tr class="border-b border-border text-xs font-semibold uppercase tracking-wide text-muted">
										<th class="py-2.5 pr-3">Job</th>
										<th class="py-2.5 pr-3">Property / Customer</th>
										<th class="py-2.5 pr-3">Window</th>
										<th class="py-2.5 pr-3">Crew</th>
										<th class="py-2.5 pr-3">Status</th>
										<th class="py-2.5 pr-3">Estimate</th>
										<th class="py-2.5 text-right">Actions</th>
									</tr>
								</thead>
								<tbody class="divide-y divide-border-subtle">
									{#each live.jobs as job (job.id)}
										{const prop = $derived(live.propertiesById.get(job.propertyId))}
										{const crew = $derived(job.crewId ? live.crewsById.get(job.crewId) : undefined)}
										<tr class="hover:bg-bg/70">
											<td class="py-3 pr-3 align-top">
												<div class="font-bold text-ink">{job.jobNumber}</div>
												<div class="text-ink">{job.title}</div>
												{#if job.tradeTag}
													<span class="text-xs text-muted">{job.tradeTag}</span>
												{/if}
											</td>
											<td class="py-3 pr-3 align-top">
												{#if prop}
													<div class="font-semibold text-ink">{prop.street}</div>
													<div class="text-muted">{prop.customerName} · {prop.customerPhone}</div>
												{:else}
													<span class="text-muted">—</span>
												{/if}
											</td>
											<td class="py-3 pr-3 align-top font-medium tabular-nums">
												{formatWindow(job.startHour, job.durationHours)}
											</td>
											<td class="py-3 pr-3 align-top">
												{#if crew}
													<span class="font-semibold text-ink">{crew.name}</span>
													<div class="text-xs text-muted">{crew.leadName}</div>
												{:else}
													<Badge tone="brand" compact>Unassigned</Badge>
												{/if}
											</td>
											<td class="py-3 pr-3 align-top">
												<Badge tone={statusTone(job.status)} compact>
													{STATUS_LABELS[job.status]}
												</Badge>
											</td>
											<td class="py-3 pr-3 align-top font-semibold tabular-nums">
												{#if isOfficeJob(job)}
													{formatCurrency(job.estimatedCents / 100)}
												{/if}
											</td>
											<td class="py-3 text-right align-top">
												<div class="inline-flex flex-wrap justify-end gap-1.5">
													<button
														type="button"
														onclick={() => void live.openJobDetail(job.id)}
														class="cb-btn cb-btn-secondary cb-btn-sm"
													>
														<span>Open</span>
													</button>
													{#if isOfficeJob(job)}
														<button
															type="button"
															onclick={() => void copyTrackingLink(job.statusToken)}
															class="cb-btn cb-btn-subtle cb-btn-sm"
														>
															<Copy class="size-3.5" aria-hidden="true" />
															<span>Status link</span>
														</button>
													{/if}
												</div>
											</td>
										</tr>
									{/each}
								</tbody>
							</table>
						</div>
					{/if}
				</section>
			{:else if activeTab === 'customers'}
				<section class="cb-card p-5 sm:p-6">
					<div class="flex flex-wrap items-center justify-between gap-3 border-b border-border pb-4">
						<div>
							<p class="cb-eyebrow">Address-first directory</p>
							<h1 class="mt-0.5 text-2xl font-bold text-ink">Customers & Properties ({live.propertiesTotal})</h1>
						</div>
						<div class="flex flex-wrap items-center gap-2">
							<input
								type="search"
								bind:value={propertySearch}
								oninput={() => void live.loadProperties(propertySearch)}
								placeholder="Search street, customer, phone, gate…"
								class="cb-input w-64"
							/>
							<button
								type="button"
								onclick={() => {
									csvSummary = null;
									csvImportOpen = true;
								}}
								class="cb-btn cb-btn-secondary"
							>
								<Upload class="size-4 text-brand" aria-hidden="true" />
								<span>Import CSV</span>
							</button>
							<button type="button" onclick={() => (newPropertyOpen = true)} class="cb-btn cb-btn-primary">
								<Plus class="size-4" aria-hidden="true" />
								<span>Add property</span>
							</button>
						</div>
					</div>

					{#if live.properties.length === 0}
						<p class="py-10 text-center text-muted">No properties match your search yet.</p>
					{:else}
						<div class="mt-4 grid gap-3 md:grid-cols-2 lg:grid-cols-3">
							{#each live.properties as prop (prop.id)}
								<article class="cb-card-muted p-4">
									<div class="flex items-start justify-between gap-2">
										<h2 class="font-bold text-ink">{prop.street}</h2>
										<Badge tone="neutral" compact>{prop.propertyType}</Badge>
									</div>
									<p class="text-sm text-muted">
										{prop.city}{prop.state ? `, ${prop.state}` : ''} {prop.zip}
									</p>
									<p class="mt-2 font-semibold text-ink">{prop.customerName}</p>
									<p class="text-sm text-muted">{prop.customerPhone || 'No phone'}</p>
									{#if prop.gateCode}
										<p class="mt-1.5 text-xs font-semibold text-brand">Gate: {prop.gateCode}</p>
									{/if}
								</article>
							{/each}
						</div>
					{/if}
				</section>
			{:else if activeTab === 'requests'}
				<section class="cb-card p-5 sm:p-6">
					<div class="flex flex-wrap items-center justify-between gap-3 border-b border-border pb-4">
						<div>
							<p class="cb-eyebrow">Public portal inbox</p>
							<h1 class="mt-0.5 text-2xl font-bold text-ink">Incoming Requests ({live.requests.length})</h1>
						</div>
						<a
							href="/request?live=1&tenant={encodeURIComponent(auth.tenant?.subdomain ?? auth.tenantSlug)}"
							target="_blank"
							rel="noopener noreferrer"
							class="cb-btn cb-btn-secondary"
						>
							<ExternalLink class="size-4" aria-hidden="true" />
							<span>Open public form</span>
						</a>
					</div>

					{#if live.requests.length === 0}
						<div class="py-12 text-center">
							<Inbox class="mx-auto size-8 text-muted" aria-hidden="true" />
							<p class="mt-2 font-semibold text-ink">Inbox is clear</p>
							<p class="mt-1 text-sm text-muted">New requests submitted on your public form appear here live via SSE.</p>
						</div>
					{:else}
						<div class="mt-4 space-y-3">
							{#each live.requests as req (req.id)}
								<article class="cb-card-muted flex flex-wrap items-start justify-between gap-4 p-4">
									<div class="min-w-0 flex-1">
										<div class="flex flex-wrap items-center gap-2">
											<h2 class="font-bold text-ink">{req.customerName}</h2>
											<Badge
												tone={req.status === 'new' ? 'brand' : req.status === 'scheduled' ? 'green' : 'neutral'}
												compact
											>
												{req.status}
											</Badge>
											{#if req.serviceType}
												<span class="text-sm font-medium text-muted">· {req.serviceType}</span>
											{/if}
										</div>
										<p class="mt-1 text-sm text-ink">
											{req.street}{req.city ? `, ${req.city}` : ''} {req.zip} · {req.customerPhone}
										</p>
										<p class="mt-1 text-sm text-muted">{req.description}</p>
									</div>
									<div class="flex flex-wrap gap-2">
										{#if req.status === 'new'}
											<button
												type="button"
												onclick={() =>
													void live.scheduleRequest(req.id, {
														scheduledDate: live.selectedDate,
														startHour: 10,
														durationHours: 2
													})}
												class="cb-btn cb-btn-primary cb-btn-sm"
											>
												<span>Schedule to board</span>
											</button>
											<button
												type="button"
												onclick={() => void live.archiveRequest(req.id)}
												class="cb-btn cb-btn-subtle cb-btn-sm"
											>
												<span>Archive</span>
											</button>
										{/if}
									</div>
								</article>
							{/each}
						</div>
					{/if}
				</section>
			{:else if activeTab === 'crews'}
				<section class="grid gap-4 lg:grid-cols-2">
					<div class="cb-card p-5 sm:p-6">
						<div class="flex items-center justify-between gap-2 border-b border-border pb-4">
							<div>
								<p class="cb-eyebrow">Field teams</p>
								<h1 class="mt-0.5 text-xl font-bold text-ink">Crews ({live.crews.length})</h1>
							</div>
							<button type="button" onclick={() => (newCrewOpen = true)} class="cb-btn cb-btn-primary cb-btn-sm">
								<Plus class="size-4" aria-hidden="true" />
								<span>Add crew</span>
							</button>
						</div>

						<div class="mt-4 space-y-2.5">
							{#each live.crews as crew (crew.id)}
								<div class="cb-card-muted flex items-center justify-between gap-3 p-3.5">
									<div>
										<div class="flex items-center gap-2">
											<span class="font-bold text-ink">{crew.name}</span>
											{#if !crew.active}
												<Badge tone="neutral" compact>Inactive</Badge>
											{/if}
										</div>
										<p class="text-sm text-muted">
											{crew.leadName || 'No lead'} · {crew.specialty || 'General'}
										</p>
										{#if crew.skills.length > 0}
											<p class="mt-1 text-xs text-muted">Skills: {crew.skills.join(', ')}</p>
										{/if}
									</div>
									<button
										type="button"
										onclick={() => void live.updateCrew(crew.id, { active: !crew.active })}
										class="cb-btn cb-btn-subtle cb-btn-sm"
									>
										<span>{crew.active ? 'Deactivate' : 'Activate'}</span>
									</button>
								</div>
							{/each}
						</div>
					</div>

					<div class="cb-card p-5 sm:p-6">
						<div class="flex items-center justify-between gap-2 border-b border-border pb-4">
							<div>
								<p class="cb-eyebrow">Availability</p>
								<h2 class="mt-0.5 text-xl font-bold text-ink">Time Off on {live.selectedDate}</h2>
							</div>
							<button
								type="button"
								onclick={() => {
									offCrewId = live.crews[0]?.id ?? '';
									offDateStart = live.selectedDate;
									offDateEnd = live.selectedDate;
									newTimeOffOpen = true;
								}}
								class="cb-btn cb-btn-secondary cb-btn-sm"
							>
								<Plus class="size-4" aria-hidden="true" />
								<span>Add time off</span>
							</button>
						</div>

						{#if live.timeOff.length === 0}
							<p class="py-8 text-center text-sm text-muted">No time-off blocks for {live.selectedDate}.</p>
						{:else}
							<div class="mt-4 space-y-2.5">
								{#each live.timeOff as block (block.id)}
									{const crew = $derived(live.crewsById.get(block.crewId))}
									<div class="cb-card-muted flex items-center justify-between gap-3 p-3.5">
										<div>
											<p class="font-bold text-ink">{crew?.name ?? 'Crew'}</p>
											<p class="text-sm text-muted">
												{block.dateStart} → {block.dateEnd} · {formatWindow(block.startHour, block.durationHours)}
											</p>
											{#if block.reason}
												<p class="text-xs text-muted">{block.reason}</p>
											{/if}
										</div>
										<button
											type="button"
											onclick={() => void live.deleteTimeOff(block.id)}
											class="cb-btn cb-btn-subtle cb-btn-sm text-danger"
										>
											<Trash2 class="size-3.5" aria-hidden="true" />
											<span>Delete</span>
										</button>
									</div>
								{/each}
							</div>
						{/if}
					</div>
				</section>
			{:else if activeTab === 'settings' && auth.isOwner}
				<section class="cb-card max-w-2xl p-5 sm:p-6">
					<div class="flex items-center gap-2 border-b border-border pb-4">
						<Settings class="size-5 text-brand" aria-hidden="true" />
						<h1 class="text-xl font-bold text-ink">Shop settings</h1>
					</div>
					<form onsubmit={handleSaveSettings} class="mt-4 space-y-4">
						<label class="block">
							<span class="cb-label">Shop name</span>
							<input bind:value={settingsShopName} required type="text" class="cb-input mt-1" />
						</label>
						<div class="grid gap-3 sm:grid-cols-2">
							<label class="block">
								<span class="cb-label">Shop phone</span>
								<input bind:value={settingsShopPhone} type="tel" class="cb-input mt-1" />
							</label>
							<label class="block">
								<span class="cb-label">City / service area</span>
								<input bind:value={settingsCityRegion} type="text" class="cb-input mt-1" />
							</label>
						</div>
						<div class="grid gap-3 sm:grid-cols-3">
							<label class="block">
								<span class="cb-label">Work start hour</span>
								<input bind:value={settingsWorkStart} min="0" max="22" type="number" class="cb-input mt-1" />
							</label>
							<label class="block">
								<span class="cb-label">Work end hour</span>
								<input bind:value={settingsWorkEnd} min="1" max="24" type="number" class="cb-input mt-1" />
							</label>
							<label class="block">
								<span class="cb-label">Terminology</span>
								<select bind:value={settingsTerminology} class="cb-select mt-1">
									<option value="Crew">Crew</option>
									<option value="Tech">Tech</option>
									<option value="Truck">Truck</option>
								</select>
							</label>
						</div>
						<button type="submit" class="cb-btn cb-btn-primary">
							<span>Save Changes</span>
						</button>
					</form>
				</section>
			{/if}
		{/if}
	</main>
</div>

<!-- Work Order Detail Modal -->
{#if live.activeJobDetail}
	{const detail = $derived(live.activeJobDetail)}
	<Modal
		open={true}
		onclose={() => live.closeJobDetail()}
		title="{detail.jobNumber} — {detail.title}"
	>
		<div class="space-y-5">
			<div class="cb-card-muted p-3.5 text-sm">
				<div class="font-bold text-ink">{detail.property.street}, {detail.property.city}</div>
				<div class="text-muted">{detail.property.customerName} · {detail.property.customerPhone}</div>
				{#if detail.property.gateCode}
					<div class="mt-1 font-semibold text-brand">Gate code: {detail.property.gateCode}</div>
				{/if}
			</div>

			<div class="flex flex-wrap items-center gap-2">
				<span class="cb-section-label">Status:</span>
				{#each ['scheduled', 'en_route', 'in_progress', 'completed'] as st (st)}
					<button
						type="button"
						onclick={() => void live.updateJobStatus(detail.id, st as LiveJobStatus)}
						class="cb-btn cb-btn-sm {detail.status === st ? 'cb-btn-primary' : 'cb-btn-subtle'}"
					>
						<span>{STATUS_LABELS[st as LiveJobStatus]}</span>
					</button>
				{/each}
			</div>

			{#if auth.isOffice}
				<form onsubmit={handleMoveJob} class="cb-card-muted space-y-3 p-3.5">
					<h3 class="cb-label">Reschedule / Move (v{detail.version})</h3>
					<div class="grid gap-2.5 sm:grid-cols-3">
						<label class="block">
							<span class="text-xs font-semibold text-muted">Crew</span>
							<select bind:value={moveCrewId} class="cb-select mt-1">
								<option value="">Unassigned</option>
								{#each live.crews as c (c.id)}
									<option value={c.id}>{c.name}</option>
								{/each}
							</select>
						</label>
						<label class="block">
							<span class="text-xs font-semibold text-muted">Date</span>
							<input bind:value={moveDate} type="date" required class="cb-input mt-1" />
						</label>
						<label class="block">
							<span class="text-xs font-semibold text-muted">Start hour</span>
							<input bind:value={moveStartHour} type="number" step="0.5" min="0" max="23" required class="cb-input mt-1" />
						</label>
					</div>
					<label class="cb-checkbox-row text-sm">
						<input type="checkbox" bind:checked={moveOverrideTimeOff} />
						<span>Override crew time-off conflicts if present</span>
					</label>
					<button type="submit" class="cb-btn cb-btn-primary cb-btn-sm">
						<span>Save Move</span>
					</button>
				</form>
			{/if}

			<div>
				<h3 class="cb-label">Checklist ({detail.checklistItems.length})</h3>
				{#if detail.checklistItems.length === 0}
					<p class="mt-1 text-sm text-muted">No checklist items on this work order.</p>
				{:else}
					<div class="mt-2 space-y-2">
						{#each detail.checklistItems as item (item.id)}
							<label class="cb-checkbox-row text-sm">
								<input
									type="checkbox"
									checked={item.done}
									onchange={(e) => void live.toggleChecklist(detail.id, item.id, e.currentTarget.checked)}
								/>
								<span class={item.done ? 'line-through text-muted' : 'text-ink'}>{item.label}</span>
							</label>
						{/each}
					</div>
				{/if}
			</div>

			<div>
				<h3 class="cb-label">Field Notes ({detail.fieldNotes.length})</h3>
				{#if detail.fieldNotes.length > 0}
					<div class="mt-2 space-y-2">
						{#each detail.fieldNotes as note (note.id)}
							<div class="cb-card-muted p-3 text-sm">
								<div class="font-semibold text-ink">{note.authorName || 'Team member'}</div>
								<p class="mt-0.5 text-muted">{note.body}</p>
							</div>
						{/each}
					</div>
				{/if}
				<form onsubmit={handleAddNote} class="mt-3 flex gap-2">
					<input
						bind:value={newNoteBody}
						placeholder="Add immutable field note…"
						type="text"
						class="cb-input flex-1"
					/>
					<button type="submit" class="cb-btn cb-btn-secondary">
						<span>Add note</span>
					</button>
				</form>
			</div>
		</div>
	</Modal>
{/if}

<!-- New Job Modal -->
<Modal open={newJobOpen} onclose={() => (newJobOpen = false)} title="New work order">
	<form onsubmit={handleCreateJob} class="space-y-3">
		<label class="block">
			<span class="cb-label">Job title</span>
			<input bind:value={jobTitle} required placeholder="AC Compressor Diagnostic" class="cb-input mt-1" />
		</label>
		<div class="grid gap-3 sm:grid-cols-2">
			<label class="block">
				<span class="cb-label">Property</span>
				<select bind:value={jobPropertyId} required class="cb-select mt-1">
					<option value="" disabled>Select property…</option>
					{#each live.properties as prop (prop.id)}
						<option value={prop.id}>{prop.street} ({prop.customerName})</option>
					{/each}
				</select>
			</label>
			<label class="block">
				<span class="cb-label">Crew (optional)</span>
				<select bind:value={jobCrewId} class="cb-select mt-1">
					<option value="">Unassigned</option>
					{#each live.crews as c (c.id)}
						<option value={c.id}>{c.name}</option>
					{/each}
				</select>
			</label>
		</div>
		<div class="grid gap-3 sm:grid-cols-3">
			<label class="block">
				<span class="cb-label">Start hour</span>
				<input bind:value={jobStartHour} type="number" step="0.5" min="0" max="23" required class="cb-input mt-1" />
			</label>
			<label class="block">
				<span class="cb-label">Duration (hrs)</span>
				<input bind:value={jobDurationHours} type="number" step="0.5" min="0.5" max="12" required class="cb-input mt-1" />
			</label>
			<label class="block">
				<span class="cb-label">Estimate ($)</span>
				<input bind:value={jobEstimatedDollars} type="number" min="0" step="1" class="cb-input mt-1" />
			</label>
		</div>
		<label class="block">
			<span class="cb-label">Trade tag</span>
			<input bind:value={jobTradeTag} type="text" class="cb-input mt-1" />
		</label>
		<label class="block">
			<span class="cb-label">Checklist items (one per line)</span>
			<textarea bind:value={jobChecklistText} rows="3" class="cb-textarea mt-1"></textarea>
		</label>
		<div class="flex justify-end gap-2 pt-2">
			<button type="button" onclick={() => (newJobOpen = false)} class="cb-btn cb-btn-subtle">Cancel</button>
			<button type="submit" class="cb-btn cb-btn-primary">Create work order</button>
		</div>
	</form>
</Modal>

<!-- New Property Modal -->
<Modal open={newPropertyOpen} onclose={() => (newPropertyOpen = false)} title="Add property">
	<form onsubmit={handleCreateProperty} class="space-y-3">
		<label class="block">
			<span class="cb-label">Street address</span>
			<input bind:value={propStreet} required class="cb-input mt-1" />
		</label>
		<div class="grid gap-3 sm:grid-cols-3">
			<label class="block">
				<span class="cb-label">City</span>
				<input bind:value={propCity} required class="cb-input mt-1" />
			</label>
			<label class="block">
				<span class="cb-label">State</span>
				<input bind:value={propState} class="cb-input mt-1" />
			</label>
			<label class="block">
				<span class="cb-label">ZIP</span>
				<input bind:value={propZip} class="cb-input mt-1" />
			</label>
		</div>
		<div class="grid gap-3 sm:grid-cols-2">
			<label class="block">
				<span class="cb-label">Customer name</span>
				<input bind:value={propCustomerName} required class="cb-input mt-1" />
			</label>
			<label class="block">
				<span class="cb-label">Phone</span>
				<input bind:value={propPhone} type="tel" class="cb-input mt-1" />
			</label>
		</div>
		<div class="grid gap-3 sm:grid-cols-2">
			<label class="block">
				<span class="cb-label">Email</span>
				<input bind:value={propEmail} type="email" class="cb-input mt-1" />
			</label>
			<label class="block">
				<span class="cb-label">Gate code</span>
				<input bind:value={propGateCode} class="cb-input mt-1" />
			</label>
		</div>
		<label class="block">
			<span class="cb-label">Access notes</span>
			<textarea bind:value={propAccessNotes} rows="2" class="cb-textarea mt-1"></textarea>
		</label>
		<div class="flex justify-end gap-2 pt-2">
			<button type="button" onclick={() => (newPropertyOpen = false)} class="cb-btn cb-btn-subtle">Cancel</button>
			<button type="submit" class="cb-btn cb-btn-primary">Save property</button>
		</div>
	</form>
</Modal>

<!-- CSV Import Modal -->
<Modal open={csvImportOpen} onclose={() => (csvImportOpen = false)} title="Import customers CSV">
	<form onsubmit={handleImportCsv} class="space-y-3">
		<p class="text-sm text-muted">
			Paste CSV rows with at least <code class="font-mono text-brand">street</code> and
			<code class="font-mono text-brand">customer_name</code> columns. Existing addresses are updated in place.
		</p>
		<textarea bind:value={csvText} rows="6" required class="cb-textarea font-mono text-xs"></textarea>
		{#if csvSummary}
			<div class="cb-card-muted p-3 text-sm">
				<p class="font-semibold text-ink">
					Created: {csvSummary.created} · Updated: {csvSummary.updated} · Skipped: {csvSummary.skipped}
				</p>
				{#if csvSummary.errors.length > 0}
					<ul class="mt-2 list-disc pl-5 text-xs text-danger">
						{#each csvSummary.errors as err (err.row)}
							<li>Row {err.row}: {err.message}</li>
						{/each}
					</ul>
				{/if}
			</div>
		{/if}
		<div class="flex justify-end gap-2 pt-2">
			<button type="button" onclick={() => (csvImportOpen = false)} class="cb-btn cb-btn-subtle">Close</button>
			<button type="submit" class="cb-btn cb-btn-primary">Run CSV import</button>
		</div>
	</form>
</Modal>

<!-- New Crew Modal -->
<Modal open={newCrewOpen} onclose={() => (newCrewOpen = false)} title="Add crew">
	<form onsubmit={handleCreateCrew} class="space-y-3">
		<label class="block">
			<span class="cb-label">Crew name</span>
			<input bind:value={crewName} required placeholder="Crew 3" class="cb-input mt-1" />
		</label>
		<div class="grid gap-3 sm:grid-cols-2">
			<label class="block">
				<span class="cb-label">Lead name</span>
				<input bind:value={crewLead} class="cb-input mt-1" />
			</label>
			<label class="block">
				<span class="cb-label">Phone</span>
				<input bind:value={crewPhone} type="tel" class="cb-input mt-1" />
			</label>
		</div>
		<div class="grid gap-3 sm:grid-cols-2">
			<label class="block">
				<span class="cb-label">Truck number</span>
				<input bind:value={crewTruck} placeholder="Truck #3" class="cb-input mt-1" />
			</label>
			<label class="block">
				<span class="cb-label">Specialty</span>
				<input bind:value={crewSpecialty} placeholder="HVAC & Cooling" class="cb-input mt-1" />
			</label>
		</div>
		<label class="block">
			<span class="cb-label">Skills (comma-separated)</span>
			<input bind:value={crewSkills} placeholder="hvac, cooling, plumbing" class="cb-input mt-1" />
		</label>
		<div class="flex justify-end gap-2 pt-2">
			<button type="button" onclick={() => (newCrewOpen = false)} class="cb-btn cb-btn-subtle">Cancel</button>
			<button type="submit" class="cb-btn cb-btn-primary">Save crew</button>
		</div>
	</form>
</Modal>

<!-- New Time-Off Modal -->
<Modal open={newTimeOffOpen} onclose={() => (newTimeOffOpen = false)} title="Add crew time off">
	<form onsubmit={handleCreateTimeOff} class="space-y-3">
		<label class="block">
			<span class="cb-label">Crew</span>
			<select bind:value={offCrewId} required class="cb-select mt-1">
				<option value="" disabled>Select crew…</option>
				{#each live.crews as c (c.id)}
					<option value={c.id}>{c.name}</option>
				{/each}
			</select>
		</label>
		<div class="grid gap-3 sm:grid-cols-2">
			<label class="block">
				<span class="cb-label">Start date</span>
				<input bind:value={offDateStart} type="date" required class="cb-input mt-1" />
			</label>
			<label class="block">
				<span class="cb-label">End date</span>
				<input bind:value={offDateEnd} type="date" required class="cb-input mt-1" />
			</label>
		</div>
		<div class="grid gap-3 sm:grid-cols-2">
			<label class="block">
				<span class="cb-label">Start hour</span>
				<input bind:value={offStartHour} type="number" step="0.5" min="0" max="23" required class="cb-input mt-1" />
			</label>
			<label class="block">
				<span class="cb-label">Duration (hrs)</span>
				<input bind:value={offDurationHours} type="number" step="0.5" min="0.5" max="24" required class="cb-input mt-1" />
			</label>
		</div>
		<label class="block">
			<span class="cb-label">Reason</span>
			<input bind:value={offReason} placeholder="Truck maintenance / PTO" class="cb-input mt-1" />
		</label>
		<div class="flex justify-end gap-2 pt-2">
			<button type="button" onclick={() => (newTimeOffOpen = false)} class="cb-btn cb-btn-subtle">Cancel</button>
			<button type="submit" class="cb-btn cb-btn-primary">Save time off</button>
		</div>
	</form>
</Modal>
