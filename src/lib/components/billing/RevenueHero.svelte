<script lang="ts">
	import RollingNumber from '#lib/components/ui/RollingNumber.svelte';
	import { DEMO_DATES, DEMO_TODAY } from '#lib/data/seed.ts';
	import type { Job } from '#lib/types/fsm.ts';
	import {
		BILLING_TIMEFRAMES,
		getBillingRange,
		type BillingTimeframe
	} from '#lib/utils/billing.ts';
	import { formatCurrency } from '#lib/utils/format.ts';
	import { glideTrack } from '#lib/utils/motion.ts';

	let {
		jobs,
		timeframe = $bindable<BillingTimeframe>('week')
	}: {
		jobs: Job[];
		timeframe?: BillingTimeframe;
	} = $props();

	let hoveredIndex = $state<number | null>(null);
	let pinnedIndex = $state<number | null>(null);

	const shortDayFmt = new Intl.DateTimeFormat('en-US', { weekday: 'short', day: 'numeric' });
	const monthDayFmt = new Intl.DateTimeFormat('en-US', { month: 'short', day: 'numeric' });

	function formatTick(iso: string, compact: boolean): string {
		const d = new Date(`${iso}T12:00:00`);
		return compact ? monthDayFmt.format(d) : shortDayFmt.format(d);
	}

	let range = $derived(getBillingRange(timeframe));

	let scopedJobs = $derived(
		jobs.filter((j) => j.status !== 'cancelled' && j.date >= range.start && j.date <= range.end)
	);

	let completedTotal = $derived(
		scopedJobs.filter((j) => j.status === 'done').reduce((sum, j) => sum + j.amount, 0)
	);
	let completedCount = $derived(scopedJobs.filter((j) => j.status === 'done').length);

	let bookedTotal = $derived(
		scopedJobs.filter((j) => j.status !== 'done').reduce((sum, j) => sum + j.amount, 0)
	);
	let bookedCount = $derived(scopedJobs.filter((j) => j.status !== 'done').length);

	let dailyBars = $derived.by(() => {
		const buckets = new Map<string, { completed: number; booked: number; count: number }>();

		if (timeframe === 'week') {
			for (const d of DEMO_DATES) {
				buckets.set(d.iso, { completed: 0, booked: 0, count: 0 });
			}
		} else {
			const dateSet = new Set<string>([DEMO_TODAY]);
			for (const j of scopedJobs) dateSet.add(j.date);
			for (const iso of [...dateSet].sort()) {
				if (iso >= range.start && iso <= range.end) {
					buckets.set(iso, { completed: 0, booked: 0, count: 0 });
				}
			}
		}

		for (const j of scopedJobs) {
			const row = buckets.get(j.date) ?? { completed: 0, booked: 0, count: 0 };
			if (j.status === 'done') row.completed += j.amount;
			else row.booked += j.amount;
			row.count += 1;
			buckets.set(j.date, row);
		}

		return [...buckets.entries()]
			.sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))
			.map(([iso, data]) => ({
				iso,
				label: formatTick(iso, timeframe !== 'week'),
				...data,
				total: data.completed + data.booked
			}));
	});

	let maxVal = $derived.by(() => {
		const peak = Math.max(1000, ...dailyBars.map((b) => Math.max(b.completed, b.booked, b.total)));
		return Math.ceil(peak / 1000) * 1000;
	});

	function shouldShowXLabel(index: number, total: number, iso: string): boolean {
		if (total <= 9) return true;
		if (index === 0 || index === total - 1 || iso === DEMO_TODAY) return true;
		const step = Math.max(2, Math.ceil(total / 7));
		// Avoid colliding right next to the last tick or today's tick
		if (total - 1 - index < Math.ceil(step / 2)) return false;
		return index % step === 0;
	}

	const CHART_W = 1040;
	const CHART_H = 186;
	const PAD_L = 54;
	const PAD_R = 18;
	const PAD_T = 14;
	const PAD_B = 30;
	const PLOT_W = CHART_W - PAD_L - PAD_R;
	const PLOT_H = CHART_H - PAD_T - PAD_B;

	let inspectedIndex = $derived(hoveredIndex ?? pinnedIndex);
	let activeBar = $derived(inspectedIndex !== null ? (dailyBars[inspectedIndex] ?? null) : null);
</script>

<section
	class="revenue-hero relative overflow-hidden rounded-2xl border border-ink bg-ink p-5 text-white shadow-sm sm:p-6"
	aria-label="Revenue summary"
>
	<div class="relative z-10 flex flex-wrap items-start justify-between gap-4">
		<div class="flex flex-wrap items-baseline gap-x-8 gap-y-3">
			<div>
				<p class="text-xs font-semibold tracking-wider text-white/75 uppercase">
					Completed revenue · {range.subtitle}
				</p>
				<p class="mt-1 text-3xl font-extrabold tracking-tight tabular-nums sm:text-4xl">
					<RollingNumber value={formatCurrency(completedTotal)} />
				</p>
				<p class="mt-0.5 text-sm text-white/75">
					{completedCount} {completedCount === 1 ? 'completed job' : 'completed jobs'}
				</p>
			</div>

			<div class="border-l border-white/15 pl-6">
				<p class="text-xs font-semibold tracking-wider text-white/75 uppercase">Booked ahead</p>
				<p class="mt-1 text-2xl font-bold tracking-tight text-white/95 tabular-nums sm:text-3xl">
					<RollingNumber value={formatCurrency(bookedTotal)} />
				</p>
				<p class="mt-0.5 text-sm text-white/70">
					{bookedCount} {bookedCount === 1 ? 'open job' : 'open jobs'}
				</p>
			</div>
		</div>

		<div
			{@attach glideTrack}
			class="cb-glide-track cb-glide-track-dark inline-flex rounded-xl border border-white/15 bg-white/8 p-1"
			role="group"
			aria-label="Revenue timeframe"
		>
			{#each BILLING_TIMEFRAMES as tf (tf.id)}
				<button
					type="button"
					aria-pressed={timeframe === tf.id}
					onclick={() => {
						timeframe = tf.id;
						hoveredIndex = null;
						pinnedIndex = null;
					}}
					class="min-h-8 cursor-pointer rounded-lg px-3 py-1 text-sm font-semibold transition-colors {timeframe === tf.id
						? 'bg-brand text-white shadow-xs'
						: 'text-white/80 hover:text-white'}"
				>
					{tf.label}
				</button>
			{/each}
		</div>
	</div>

	<div class="relative z-10 mt-5 border-t border-white/12 pt-4">
		<div class="mb-2 flex flex-wrap items-center justify-between gap-2 text-xs text-white/80">
			<div class="flex items-center gap-4">
				<span class="inline-flex items-center gap-1.5 font-medium">
					<span class="size-2.5 rounded-xs bg-brand ring-1 ring-white/25"></span>
					Completed
				</span>
				<span class="inline-flex items-center gap-1.5 font-medium">
					<span class="size-2.5 rounded-xs bg-white/35"></span>
					Booked ahead
				</span>
			</div>
			<div class="min-h-4 font-medium tabular-nums" aria-live="polite">
				{#if activeBar}
					<span class="text-white">{activeBar.label}:</span>
					<span class="ml-1.5 text-brand-border">{formatCurrency(activeBar.completed)} completed</span>
					<span class="mx-1 text-white/45">·</span>
					<span class="text-white/85">{formatCurrency(activeBar.booked)} booked</span>
				{:else}
					<span class="text-white/70">Tap or hover any day to inspect daily totals</span>
				{/if}
			</div>
		</div>

		<svg
			viewBox="0 0 {CHART_W} {CHART_H}"
			class="h-44 w-full overflow-visible sm:h-48"
			role="img"
			aria-label="Daily bar chart comparing completed revenue and booked ahead revenue for {range.subtitle}"
		>
			{#each [0, 0.5, 1] as ratio (ratio)}
				{const y = $derived(PAD_T + PLOT_H * (1 - ratio))}
				{const tickVal = $derived(Math.round(maxVal * ratio))}
				<line
					x1={PAD_L}
					y1={y}
					x2={CHART_W - PAD_R}
					y2={y}
					stroke="currentColor"
					stroke-opacity={ratio === 0 ? 0.28 : 0.14}
					stroke-dasharray={ratio === 0 ? undefined : '3 4'}
				/>
				<text
					x={PAD_L - 10}
					y={y + 4}
					text-anchor="end"
					class="fill-white/85 text-[12px] font-semibold tabular-nums"
				>
					{tickVal === 0 ? '$0' : `$${(tickVal / 1000).toFixed(tickVal % 1000 === 0 ? 0 : 1)}k`}
				</text>
			{/each}

			{#each dailyBars as bar, i (bar.iso)}
				{const slotW = $derived(PLOT_W / Math.max(1, dailyBars.length))}
				{const cx = $derived(PAD_L + slotW * i + slotW / 2)}
				{const barW = $derived(Math.min(36, Math.max(5, slotW * 0.36)))}
				{const gap = $derived(Math.min(4, Math.max(1.5, slotW * 0.05)))}
				{const compH = $derived((bar.completed / maxVal) * PLOT_H)}
				{const bookH = $derived((bar.booked / maxVal) * PLOT_H)}
				{const isToday = $derived(bar.iso === DEMO_TODAY)}
				{const isActive = $derived(inspectedIndex === i)}
				{const showLabel = $derived(shouldShowXLabel(i, dailyBars.length, bar.iso))}

				<g
					role="button"
					tabindex="0"
					aria-label="{bar.label}: {formatCurrency(bar.completed)} completed, {formatCurrency(bar.booked)} booked ahead"
					onmouseenter={() => (hoveredIndex = i)}
					onmouseleave={() => (hoveredIndex = null)}
					onclick={() => (pinnedIndex = pinnedIndex === i ? null : i)}
					onkeydown={(e) => {
						if (e.key === 'Enter' || e.key === ' ') {
							e.preventDefault();
							pinnedIndex = pinnedIndex === i ? null : i;
						}
					}}
					class="cursor-pointer focus:outline-none"
				>
					<title>
						{bar.label}: {formatCurrency(bar.completed)} completed, {formatCurrency(bar.booked)} booked ahead
					</title>
					<rect
						x={PAD_L + slotW * i + 1}
						y={PAD_T}
						width={Math.max(4, slotW - 2)}
						height={PLOT_H}
						rx="5"
						fill="currentColor"
						fill-opacity={isActive ? 0.1 : 0}
					/>

					<!-- Completed bar (brand accent) -->
					<rect
						x={cx - barW - gap / 2}
						y={PAD_T + PLOT_H - Math.max(bar.completed > 0 ? 3 : 0, compH)}
						width={barW}
						height={Math.max(bar.completed > 0 ? 3 : 0, compH)}
						rx="3"
						class="fill-brand transition-opacity"
						opacity={inspectedIndex === null || isActive ? 1 : 0.55}
					/>

					<!-- Booked ahead bar (muted light gray) -->
					<rect
						x={cx + gap / 2}
						y={PAD_T + PLOT_H - Math.max(bar.booked > 0 ? 3 : 0, bookH)}
						width={barW}
						height={Math.max(bar.booked > 0 ? 3 : 0, bookH)}
						rx="3"
						fill="currentColor"
						fill-opacity={inspectedIndex === null || isActive ? 0.38 : 0.2}
					/>

					{#if showLabel}
						<text
							x={cx}
							y={CHART_H - 7}
							text-anchor="middle"
							class="text-[11px] font-semibold {isToday ? 'fill-brand-border' : 'fill-white/80'}"
						>
							{bar.label}
						</text>
					{/if}
				</g>
			{/each}
		</svg>
	</div>
</section>

<style>
	.revenue-hero {
		background-image: radial-gradient(
			circle at 92% 8%,
			color-mix(in srgb, var(--color-brand) 44%, transparent) 0%,
			transparent 55%
		);
	}
</style>
