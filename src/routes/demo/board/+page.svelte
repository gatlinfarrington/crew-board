<script lang="ts">
	import DailyDispatchGrid from '#lib/components/board/DailyDispatchGrid.svelte';
	import MapDispatchView from '#lib/components/board/MapDispatchView.svelte';
	import MonthDispatchGrid from '#lib/components/board/MonthDispatchGrid.svelte';
	import ScheduleJob from '#lib/components/board/ScheduleJob.svelte';
	import TimeOffModal from '#lib/components/board/TimeOffModal.svelte';
	import WeeklyDispatchGrid from '#lib/components/board/WeeklyDispatchGrid.svelte';
	import FieldSelect from '#lib/components/ui/FieldSelect.svelte';
	import PageHeader from '#lib/components/ui/PageHeader.svelte';
	import RollingNumber from '#lib/components/ui/RollingNumber.svelte';
	import { dateOptions } from '#lib/data/scheduleOptions.ts';
	import { DEMO_DATES } from '#lib/data/seed.ts';
	import { demo } from '#lib/stores/demo.svelte.ts';
	import type { Job } from '#lib/types/fsm.ts';
	import { formatCurrency } from '#lib/utils/format.ts';
	import { animateStepSlide, glideTrack } from '#lib/utils/motion.ts';
	import {
		CalendarOff,
		ChevronLeft,
		ChevronRight,
		MapPin,
		Printer,
		Search,
		Smartphone,
		Sparkles
	} from '@lucide/svelte';

	type ViewMode = 'daily' | 'weekly' | 'monthly' | 'map';

	let viewMode = $state<ViewMode>('daily');
	let boardFilter = $state('');
	let width = $state(0);
	let timeOffOpen = $state(false);
	let daySlideEl: HTMLDivElement | undefined = $state();

	// Fall back to Daily if the active view is turned off by tenant config
	$effect(() => {
		if (viewMode === 'weekly' && !demo.features.weekView) viewMode = 'daily';
		if (viewMode === 'monthly' && !demo.features.monthView) viewMode = 'daily';
		if (viewMode === 'map' && !demo.features.dispatchMap) viewMode = 'daily';
	});

	let daily = $derived(viewMode === 'daily');
	let weekly = $derived(viewMode === 'weekly');
	let monthly = $derived(viewMode === 'monthly');
	let mapView = $derived(viewMode === 'map');
	let singleDay = $derived(daily || mapView);
	let dates = $derived(
		singleDay
			? [{ iso: demo.selectedDate, short: demo.selectedDate, label: demo.selectedDate }]
			: [...DEMO_DATES]
	);
	let minGridWidth = $derived(daily ? 260 + 74 + demo.crews.length * 142 : 150 + DEMO_DATES.length * 150);
	let agenda = $derived(!monthly && !mapView && width > 0 && width < minGridWidth);
	let query = $derived(boardFilter.trim().toLowerCase());
	let ordered = $derived(
		[...demo.jobs]
			.filter((j) => j.status !== 'cancelled')
			.sort((a, b) => a.startHour - b.startHour)
	);

	function matches(job: Job) {
		if (!query) return true;
		const property = demo.getProperty(job.propertyId);
		return [
			job.title,
			job.jobNumber,
			job.tradeTag,
			property?.street,
			property?.city,
			property?.customerName,
			demo.getCrew(job.crewId)?.name ?? 'Unassigned'
		].some((value) => value?.toLowerCase().includes(query));
	}

	// Check before filtering: a hidden job can still double-book a crew.
	let conflicts = $derived.by(() => {
		const ids = new Set<string>();
		const latest = new Map<string, Job>();
		for (const job of ordered) {
			if (!job.crewId) continue;
			const key = `${job.date}:${job.crewId}`;
			const previous = latest.get(key);
			if (previous && previous.startHour + previous.durationHours > job.startHour) {
				ids.add(previous.id);
				ids.add(job.id);
			}
			if (!previous || previous.startHour + previous.durationHours < job.startHour + job.durationHours) {
				latest.set(key, job);
			}
		}
		return ids;
	});

	let filteredOrdered = $derived(ordered.filter((job) => matches(job)));

	let byDate = $derived.by(() => {
		const days = new Map<string, Job[]>();
		for (const job of filteredOrdered) {
			const day = days.get(job.date);
			if (day) day.push(job);
			else days.set(job.date, [job]);
		}
		return days;
	});

	let jobs = $derived(
		monthly
			? filteredOrdered.filter((j) => j.date.startsWith(demo.selectedDate.slice(0, 7)))
			: dates.flatMap((date) => byDate.get(date.iso) ?? [])
	);
	let revenue = $derived(jobs.reduce((total, job) => total + job.amount, 0));
	let unassigned = $derived(
		demo.jobs.filter(
			(job) => job.date === demo.selectedDate && !job.crewId && job.status !== 'cancelled'
		).length
	);
	let dayTimeOff = $derived(demo.timeOff.filter((block) => block.date === demo.selectedDate));

	function stepDate(delta: number) {
		const d = new Date(`${demo.selectedDate}T12:00:00`);
		d.setDate(d.getDate() + delta);
		demo.selectedDate = d.toISOString().slice(0, 10);
		animateStepSlide(daySlideEl, delta, 20);
	}

	function showDay(iso: string) {
		demo.selectedDate = iso;
		viewMode = 'daily';
	}
</script>

<div bind:clientWidth={width} class="min-w-0 space-y-4" data-sveltekit-preload-data="tap">
	<PageHeader title="Schedule">
		{#snippet descriptionSnippet()}
			<span aria-live="polite">
				{jobs.length} {query ? 'matching ' : ''}{jobs.length === 1 ? 'job' : 'jobs'} ·
				<RollingNumber value={formatCurrency(revenue)} />
			</span>
			{#if daily && !agenda && jobs.length}
				<span class="ml-2">Drag a job to move it or click to edit.</span>
			{/if}
		{/snippet}

		{#snippet actions()}
			{#if demo.features.timeOff}
				<button
					type="button"
					onclick={() => (timeOffOpen = true)}
					class="cb-btn cb-btn-secondary max-sm:grow max-sm:px-3"
				>
					<CalendarOff class="size-4" aria-hidden="true" />
					<span>Time off</span>
				</button>
			{/if}
			{#if demo.features.printSheets}
				<a href="/demo/print" class="cb-btn cb-btn-secondary max-sm:grow max-sm:px-3">
					<Printer class="size-4" aria-hidden="true" />
					Print sheets
				</a>
			{/if}
			{#if demo.features.mobileCrewApp}
				<a href="/demo/crew" class="cb-btn cb-btn-secondary max-sm:grow max-sm:px-3">
					<Smartphone class="size-4" aria-hidden="true" />
					{demo.termSingular} view
				</a>
			{/if}
			{#if daily && agenda && unassigned && demo.features.autoAssign}
				<button
					type="button"
					onclick={() => demo.autoAssignJobsForDate(demo.selectedDate)}
					class="cb-btn cb-btn-primary max-sm:grow"
				>
					<Sparkles class="size-4" aria-hidden="true" />
					Auto-assign {query ? 'all ' : ''}{unassigned} {unassigned === 1 ? 'job' : 'jobs'}
				</button>
			{/if}
		{/snippet}

		{#snippet toolbar()}
			<div class="flex flex-col gap-2.5 sm:flex-row sm:flex-wrap sm:items-center sm:gap-3">
				<div
					{@attach glideTrack}
					class="cb-segmented cb-glide-track w-fit"
					role="group"
					aria-label="Schedule view"
				>
					<button
						type="button"
						aria-pressed={daily}
						onclick={() => (viewMode = 'daily')}
						class="cb-segmented-item max-sm:px-3 {daily ? 'cb-segmented-item-active' : ''}"
					>
						Day
					</button>
					{#if demo.features.weekView}
						<button
							type="button"
							aria-pressed={weekly}
							onclick={() => (viewMode = 'weekly')}
							class="cb-segmented-item max-sm:px-3 {weekly ? 'cb-segmented-item-active' : ''}"
						>
							Week
						</button>
					{/if}
					{#if demo.features.monthView}
						<button
							type="button"
							aria-pressed={monthly}
							onclick={() => (viewMode = 'monthly')}
							class="cb-segmented-item max-sm:px-3 {monthly ? 'cb-segmented-item-active' : ''}"
						>
							Month
						</button>
					{/if}
					{#if demo.features.dispatchMap}
						<button
							type="button"
							aria-pressed={mapView}
							onclick={() => (viewMode = 'map')}
							class="cb-segmented-item inline-flex items-center gap-1 max-sm:px-3 {mapView
								? 'cb-segmented-item-active'
								: ''}"
						>
							<MapPin class="size-3.5" aria-hidden="true" />
							<span>Map</span>
						</button>
					{/if}
				</div>

				{#if singleDay}
					<div class="flex min-w-0 items-center gap-1.5">
						<button
							type="button"
							onclick={() => stepDate(-1)}
							aria-label="Previous day"
							class="cb-btn cb-btn-secondary gap-0.5 px-2"
						>
							<ChevronLeft class="hidden size-4 sm:block" aria-hidden="true" />
							Prev
						</button>
						<FieldSelect
							label="Schedule date"
							hideLabel
							bind:value={demo.selectedDate}
							class="flex-1 font-semibold sm:w-64 sm:flex-auto"
							options={dateOptions(demo.selectedDate, width < 600)}
						/>
						<button
							type="button"
							onclick={() => stepDate(1)}
							aria-label="Next day"
							class="cb-btn cb-btn-secondary gap-0.5 px-2"
						>
							Next
							<ChevronRight class="hidden size-4 sm:block" aria-hidden="true" />
						</button>
					</div>
				{:else if weekly}
					<span class="py-1 text-center font-semibold sm:py-2">
						{DEMO_DATES[0]?.short} – {DEMO_DATES.at(-1)?.short}
					</span>
				{/if}

				<div class="relative w-full min-w-0 sm:ml-auto sm:w-60">
					<Search
						class="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-muted"
						aria-hidden="true"
					/>
					<input
						bind:value={boardFilter}
						type="search"
						aria-label="Filter schedule"
						placeholder="Filter jobs…"
						class="cb-input-search"
					/>
				</div>
			</div>
		{/snippet}
	</PageHeader>

	{#if query && !jobs.length && !monthly}
		<div class="cb-card space-y-3 p-8 text-center">
			<p class="font-semibold [overflow-wrap:anywhere]">No jobs match “{boardFilter}”.</p>
			<button type="button" class="cb-btn cb-btn-secondary" onclick={() => (boardFilter = '')}>
				Clear filter
			</button>
		</div>
	{:else if mapView}
		<MapDispatchView
			{jobs}
			totalUnassigned={unassigned}
			hasFilter={!!query}
			onAutoAssign={() => demo.autoAssignJobsForDate(demo.selectedDate)}
		/>
	{:else if monthly}
		<MonthDispatchGrid
			jobs={filteredOrdered}
			timeOff={demo.timeOff}
			onSelectDate={showDay}
		/>
	{:else if agenda}
		{#each dates as date (date.iso)}
			<section aria-label={date.label} class="cb-card space-y-2 p-2.5 sm:p-4">
				{#if !daily}
					<button
						type="button"
						class="flex min-h-11 w-full cursor-pointer items-center justify-between gap-2 px-1 text-left font-bold hover:text-brand"
						onclick={() => showDay(date.iso)}
					>
						{date.label}
						<span class="flex items-center text-sm font-semibold text-brand">
							View day <ChevronRight class="size-4" aria-hidden="true" />
						</span>
					</button>
				{/if}
				{#each byDate.get(date.iso) ?? [] as job (job.id)}
					<ScheduleJob {job} conflict={conflicts.has(job.id)} agenda />
				{:else}
					<p class="p-4 text-center text-muted">{query ? 'No matching jobs' : 'No jobs scheduled'}</p>
				{/each}
			</section>
		{/each}
	{:else if daily}
		<div bind:this={daySlideEl}>
			<DailyDispatchGrid
				{jobs}
				{conflicts}
				timeOff={dayTimeOff}
				totalUnassigned={unassigned}
				hasFilter={!!query}
				onAutoAssign={() => demo.autoAssignJobsForDate(demo.selectedDate)}
			/>
		</div>
	{:else}
		<WeeklyDispatchGrid {byDate} {conflicts} onSelectDate={showDay} />
	{/if}
</div>

<TimeOffModal open={timeOffOpen} onclose={() => (timeOffOpen = false)} />
