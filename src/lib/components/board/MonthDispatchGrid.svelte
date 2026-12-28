<script lang="ts">
	import RollingNumber from '#lib/components/ui/RollingNumber.svelte';
	import { DEMO_TODAY } from '#lib/data/seed.ts';
	import { demo } from '#lib/stores/demo.svelte.ts';
	import type { Job, TimeOffBlock } from '#lib/types/fsm.ts';
	import { formatCurrency } from '#lib/utils/format.ts';
	import { animateStepSlide } from '#lib/utils/motion.ts';
	import { ChevronLeft, ChevronRight } from '@lucide/svelte';

	let {
		jobs,
		timeOff,
		onSelectDate
	}: {
		jobs: Job[];
		timeOff: TimeOffBlock[];
		onSelectDate: (iso: string) => void;
	} = $props();

	let initialYear = $derived(Number(demo.selectedDate.slice(0, 4)) || 2026);
	let initialMonth = $derived((Number(demo.selectedDate.slice(5, 7)) || 12) - 1);

	let viewYear = $state(2026);
	let viewMonth = $state(11); // 0-indexed (11 = December)
	let gridEl: HTMLDivElement | undefined = $state();

	$effect(() => {
		viewYear = initialYear;
		viewMonth = initialMonth;
	});

	const monthHeadingFmt = new Intl.DateTimeFormat('en-US', { month: 'long', year: 'numeric' });
	const WEEKDAYS = [
		{ full: 'Sun', short: 'S' },
		{ full: 'Mon', short: 'M' },
		{ full: 'Tue', short: 'T' },
		{ full: 'Wed', short: 'W' },
		{ full: 'Thu', short: 'T' },
		{ full: 'Fri', short: 'F' },
		{ full: 'Sat', short: 'S' }
	] as const;

	function toIso(year: number, monthIndex: number, day: number): string {
		const d = new Date(year, monthIndex, day);
		const y = d.getFullYear();
		const m = String(d.getMonth() + 1).padStart(2, '0');
		const dd = String(d.getDate()).padStart(2, '0');
		return `${y}-${m}-${dd}`;
	}

	function formatCompactCurrency(amount: number): string {
		if (amount >= 1000) {
			const k = amount / 1000;
			return `$${k >= 10 ? k.toFixed(1).replace(/\.0$/, '') : k.toFixed(1).replace(/\.0$/, '')}k`;
		}
		return formatCurrency(amount);
	}

	function stepMonth(delta: number) {
		const next = new Date(viewYear, viewMonth + delta, 1);
		viewYear = next.getFullYear();
		viewMonth = next.getMonth();
		animateStepSlide(gridEl, delta, 28);
	}

	let statsByDate = $derived.by(() => {
		const map = new Map<string, { count: number; revenue: number; unassigned: number; timeOff: number }>();
		for (const job of jobs) {
			if (job.status === 'cancelled') continue;
			const row = map.get(job.date) ?? { count: 0, revenue: 0, unassigned: 0, timeOff: 0 };
			row.count += 1;
			row.revenue += job.amount;
			if (!job.crewId) row.unassigned += 1;
			map.set(job.date, row);
		}
		for (const block of timeOff) {
			const row = map.get(block.date) ?? { count: 0, revenue: 0, unassigned: 0, timeOff: 0 };
			row.timeOff += 1;
			map.set(block.date, row);
		}
		return map;
	});

	let cells = $derived.by(() => {
		const firstDow = new Date(viewYear, viewMonth, 1).getDay();
		const daysInMonth = new Date(viewYear, viewMonth + 1, 0).getDate();
		const totalCells = Math.ceil((firstDow + daysInMonth) / 7) * 7;
		return Array.from({ length: totalCells }, (_, idx) => {
			const dayOffset = idx - firstDow + 1;
			const dateObj = new Date(viewYear, viewMonth, dayOffset);
			const iso = toIso(dateObj.getFullYear(), dateObj.getMonth(), dateObj.getDate());
			const inMonth = dateObj.getMonth() === viewMonth;
			return {
				iso,
				dayNumber: dateObj.getDate(),
				inMonth,
				isToday: iso === DEMO_TODAY,
				isSelected: iso === demo.selectedDate,
				stats: statsByDate.get(iso) ?? { count: 0, revenue: 0, unassigned: 0, timeOff: 0 }
			};
		});
	});

	let monthSummary = $derived.by(() => {
		let count = 0;
		let revenue = 0;
		for (const cell of cells) {
			if (!cell.inMonth) continue;
			count += cell.stats.count;
			revenue += cell.stats.revenue;
		}
		return { count, revenue };
	});
</script>

<div class="cb-card overflow-clip">
	<div class="flex flex-wrap items-center justify-between gap-2.5 border-b border-border bg-bg/60 px-3 py-3 sm:px-4">
		<div class="flex items-center gap-1.5 sm:gap-2">
			<button
				type="button"
				onclick={() => stepMonth(-1)}
				aria-label="Previous month"
				class="cb-btn cb-btn-secondary cb-btn-sm px-2.5"
			>
				<ChevronLeft class="size-4" aria-hidden="true" />
				<span>Prev</span>
			</button>
			<h2 class="min-w-36 text-center text-base font-bold text-ink sm:min-w-40">
				{monthHeadingFmt.format(new Date(viewYear, viewMonth, 1))}
			</h2>
			<button
				type="button"
				onclick={() => stepMonth(1)}
				aria-label="Next month"
				class="cb-btn cb-btn-secondary cb-btn-sm px-2.5"
			>
				<span>Next</span>
				<ChevronRight class="size-4" aria-hidden="true" />
			</button>
		</div>
		<p class="text-sm font-medium text-muted tabular-nums">
			<strong class="text-ink"><RollingNumber value={String(monthSummary.count)} /></strong>
			{monthSummary.count === 1 ? 'job' : 'jobs'} ·
			<strong class="text-ink"><RollingNumber value={formatCurrency(monthSummary.revenue)} /></strong>
			<span class="ml-1.5 hidden sm:inline">Click any day for hourly dispatch.</span>
		</p>
	</div>

	<div class="grid grid-cols-7 border-b border-border bg-surface text-center text-xs font-semibold tracking-wide text-muted uppercase">
		{#each WEEKDAYS as day, idx (idx)}
			<div class="border-r border-border py-2 last:border-r-0 sm:py-2.5">
				<span class="hidden sm:inline">{day.full}</span>
				<span class="sm:hidden">{day.short}</span>
			</div>
		{/each}
	</div>

	<div bind:this={gridEl} class="grid grid-cols-7">
		{#each cells as cell (cell.iso)}
			<button
				type="button"
				onclick={() => onSelectDate(cell.iso)}
				aria-label="Open schedule for {cell.iso}, {cell.stats.count} {cell.stats.count === 1 ? 'job' : 'jobs'}, {formatCurrency(cell.stats.revenue)}{cell.stats.unassigned > 0 ? `, ${cell.stats.unassigned} unassigned` : ''}{cell.stats.timeOff > 0 ? `, ${cell.stats.timeOff} time off` : ''}"
				class="group flex min-h-[92px] min-w-0 cursor-pointer flex-col justify-between border-r border-b border-border p-1 text-left transition-colors last:border-r-0 hover:bg-brand-soft/45 focus-visible:-outline-offset-2 sm:min-h-[118px] sm:p-2.5
					{cell.inMonth ? 'bg-surface' : 'bg-bg/70 text-muted/70'}
					{cell.isSelected ? 'ring-2 ring-brand ring-inset' : ''}"
			>
				<div class="flex w-full flex-col items-start gap-1 sm:flex-row sm:items-center sm:justify-between">
					<span
						class="inline-flex size-6 shrink-0 items-center justify-center rounded-full text-xs font-bold tabular-nums sm:size-7 sm:text-sm
							{cell.isToday
								? 'bg-brand text-white'
								: cell.inMonth
									? 'text-ink group-hover:text-brand'
									: 'text-muted/70'}"
					>
						{cell.dayNumber}
					</span>
					{#if cell.stats.unassigned > 0}
						<span
							class="inline-flex max-w-full items-center rounded-full bg-brand-soft px-1.5 py-0.5 text-[10px] leading-none font-bold text-brand tabular-nums sm:text-[11px]"
						>
							<span class="hidden sm:inline">{cell.stats.unassigned} to assign</span>
							<span class="sm:hidden">{cell.stats.unassigned}?</span>
						</span>
					{/if}
				</div>

				<div class="mt-1.5 min-w-0 space-y-0.5 sm:mt-2 sm:space-y-1">
					{#if cell.stats.count > 0}
						<div class="inline-flex max-w-full items-center rounded bg-bg px-1 py-0.5 text-[10px] leading-tight font-semibold text-ink tabular-nums sm:rounded-md sm:px-2 sm:text-xs">
							<span>{cell.stats.count}</span>
							<span class="ml-0.5 hidden sm:inline">{cell.stats.count === 1 ? 'job' : 'jobs'}</span>
							<span class="ml-0.5 sm:hidden">j</span>
						</div>
						<div class="text-[11px] leading-tight font-bold text-brand tabular-nums sm:text-sm">
							<span class="hidden sm:inline">{formatCurrency(cell.stats.revenue)}</span>
							<span class="sm:hidden">{formatCompactCurrency(cell.stats.revenue)}</span>
						</div>
					{:else}
						<div class="hidden text-xs text-muted/55 sm:block">No jobs</div>
					{/if}
					{#if cell.stats.timeOff > 0}
						<div class="text-[10px] leading-tight font-medium text-muted tabular-nums sm:text-[11px]">
							<span class="hidden sm:inline">{cell.stats.timeOff} time off</span>
							<span class="sm:hidden">{cell.stats.timeOff} off</span>
						</div>
					{/if}
				</div>
			</button>
		{/each}
	</div>
</div>
