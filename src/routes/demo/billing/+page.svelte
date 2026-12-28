<script lang="ts">
	import RevenueHero from '#lib/components/billing/RevenueHero.svelte';
	import FieldSelect from '#lib/components/ui/FieldSelect.svelte';
	import FilterPills from '#lib/components/ui/FilterPills.svelte';
	import PageHeader from '#lib/components/ui/PageHeader.svelte';
	import RollingNumber from '#lib/components/ui/RollingNumber.svelte';
	import { billingLabel, demo, formatCurrency } from '#lib/stores/demo.svelte.ts';
	import type { BillingStatus } from '#lib/types/fsm.ts';
	import { getBillingRange, type BillingTimeframe } from '#lib/utils/billing.ts';
	import { downloadCsv } from '#lib/utils/browser.ts';
	import { formatJobDate } from '#lib/utils/format.ts';
	import { Download } from '@lucide/svelte';

	let timeframe = $state<BillingTimeframe>('week');
	let billingFilter = $state<'all' | BillingStatus>('all');
	const billingStatuses: BillingStatus[] = ['ready', 'invoiced', 'paid'];
	const billingOptions = billingStatuses.map((value) => ({ value, label: billingLabel(value) }));

	let range = $derived(getBillingRange(timeframe));

	// Single source of truth: every KPI, crew total, table row, and CSV export matches the active hero timeframe
	let scopedJobs = $derived(
		demo.jobs.filter((j) => j.date >= range.start && j.date <= range.end)
	);

	let completedJobs = $derived(
		scopedJobs
			.filter((j) => j.status === 'done')
			.sort((a, b) => (a.date < b.date ? 1 : a.date > b.date ? -1 : b.startHour - a.startHour))
	);

	let upcomingJobs = $derived(
		scopedJobs.filter((j) => j.status !== 'done' && j.status !== 'cancelled')
	);

	let cancelledJobs = $derived(scopedJobs.filter((j) => j.status === 'cancelled'));

	let finishedRevenue = $derived(completedJobs.reduce((sum, j) => sum + j.amount, 0));
	let bookedAheadRevenue = $derived(upcomingJobs.reduce((sum, j) => sum + j.amount, 0));
	let cancelledRevenue = $derived(cancelledJobs.reduce((sum, j) => sum + j.amount, 0));
	let averageJobValue = $derived(
		completedJobs.length === 0 ? 0 : Math.round(finishedRevenue / completedJobs.length)
	);

	let filterOptions = $derived([
		{ value: 'all' as const, label: 'All', count: completedJobs.length },
		...billingStatuses.map((st) => ({
			value: st,
			label: billingLabel(st),
			count: completedJobs.filter((j) => j.billingStatus === st).length
		}))
	]);

	let filteredCompleted = $derived(
		completedJobs.filter((j) => (billingFilter === 'all' ? true : j.billingStatus === billingFilter))
	);

	let crewBreakdown = $derived.by(() => {
		const rows = demo.crews.map((crew) => {
			const cJobs = scopedJobs.filter((j) => j.crewId === crew.id && j.status !== 'cancelled');
			const doneRev = cJobs
				.filter((j) => j.status === 'done')
				.reduce((sum, j) => sum + j.amount, 0);
			const bookedRev = cJobs
				.filter((j) => j.status !== 'done')
				.reduce((sum, j) => sum + j.amount, 0);
			return {
				crew,
				doneRev,
				bookedRev,
				totalRev: doneRev + bookedRev,
				jobCount: cJobs.length
			};
		});
		const maxTotal = Math.max(1, ...rows.map((r) => r.totalRev));
		return rows.map((r) => ({ ...r, pct: Math.round((r.totalRev / maxTotal) * 100) }));
	});

	let busiestCrew = $derived.by(() => {
		const active = crewBreakdown.filter((r) => r.jobCount > 0);
		return [...active].sort((a, b) => b.jobCount - a.jobCount || b.totalRev - a.totalRev)[0] ?? null;
	});

	function exportBookkeeperCsv() {
		const headers = [
			'Work Order',
			'Date',
			'Customer Name',
			'Property Address',
			'Job Title',
			demo.termSingular,
			'Amount USD',
			'Billing Status',
			'Office Notes'
		];

		const rows = filteredCompleted.map((job) => {
			const prop = demo.getProperty(job.propertyId);
			const crew = demo.getCrew(job.crewId);
			return [
				job.jobNumber,
				job.date,
				prop?.customerName ?? '',
				prop ? `${prop.street}, ${prop.city}, ${prop.state} ${prop.zip}` : '',
				job.title,
				crew?.name ?? 'Unassigned',
				job.amount,
				billingLabel(job.billingStatus),
				job.officeNotes
			];
		});

		const filename = `${demo.settings.subdomain}-bookkeeper-${range.slug}.csv`;
		downloadCsv(filename, headers, rows);
		demo.showBanner(
			`Exported ${filteredCompleted.length} ${filteredCompleted.length === 1 ? 'job' : 'jobs'} (${range.label}) to CSV`
		);
	}
</script>

<div class="space-y-4 [overflow-wrap:anywhere]">
	<PageHeader title="Billing & Reports">
		{#snippet actions()}
			{#if demo.features.csvExport}
				<button
					type="button"
					disabled={!filteredCompleted.length}
					onclick={exportBookkeeperCsv}
					class="cb-btn cb-btn-primary"
				>
					<Download class="h-4 w-4" />
					<span>
						Export {filteredCompleted.length} {filteredCompleted.length === 1 ? 'job' : 'jobs'} to CSV
					</span>
				</button>
			{/if}
		{/snippet}
	</PageHeader>

	<RevenueHero jobs={demo.jobs} bind:timeframe />

	<dl class="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-5">
		<div class="cb-card p-4">
			<dt class="text-sm font-medium text-muted">Completed work</dt>
			<dd class="mt-1 text-xl font-bold tabular-nums sm:text-2xl">
				<RollingNumber value={formatCurrency(finishedRevenue)} />
			</dd>
			<dd class="mt-0.5 text-xs text-muted">
				{completedJobs.length} {completedJobs.length === 1 ? 'finished job' : 'finished jobs'}
			</dd>
		</div>
		<div class="cb-card p-4">
			<dt class="text-sm font-medium text-muted">Booked ahead</dt>
			<dd class="mt-1 text-xl font-bold tabular-nums sm:text-2xl">
				<RollingNumber value={formatCurrency(bookedAheadRevenue)} />
			</dd>
			<dd class="mt-0.5 text-xs text-muted">
				{upcomingJobs.length} {upcomingJobs.length === 1 ? 'open job' : 'open jobs'}
			</dd>
		</div>
		<div class="cb-card p-4">
			<dt class="text-sm font-medium text-muted">Average per job</dt>
			<dd class="mt-1 text-xl font-bold tabular-nums sm:text-2xl">
				<RollingNumber value={formatCurrency(averageJobValue)} />
			</dd>
			<dd class="mt-0.5 text-xs text-muted">Completed average</dd>
		</div>
		<div class="cb-card p-4">
			<dt class="text-sm font-medium text-muted">Busiest {demo.termSingular.toLowerCase()}</dt>
			<dd class="mt-1 truncate text-lg font-bold sm:text-xl" title={busiestCrew?.crew.name}>
				{busiestCrew ? busiestCrew.crew.name.split(' (')[0] : '—'}
			</dd>
			<dd class="mt-0.5 text-xs text-muted">
				{#if busiestCrew}
					{busiestCrew.jobCount} jobs · {formatCurrency(busiestCrew.totalRev)}
				{:else}
					No active jobs
				{/if}
			</dd>
		</div>
		<div class="cb-card col-span-2 p-4 sm:col-span-1">
			<dt class="text-sm font-medium text-muted">Cancelled jobs</dt>
			<dd class="mt-1 text-xl font-bold text-danger tabular-nums sm:text-2xl">
				{cancelledJobs.length}
			</dd>
			<dd class="mt-0.5 text-xs font-medium text-danger/85 tabular-nums">
				{formatCurrency(cancelledRevenue)} lost
			</dd>
		</div>
	</dl>

	<section class="cb-card p-4 sm:p-5">
		<div class="flex flex-wrap items-baseline justify-between gap-2">
			<h2 class="text-lg font-bold text-ink">
				Job totals by {demo.termSingular.toLowerCase()}
			</h2>
			<p class="text-sm text-muted">
				{range.subtitle} · Completed and booked jobs assigned to each {demo.termSingular.toLowerCase()}.
			</p>
		</div>
		<div class="mt-4 space-y-3.5">
			{#each crewBreakdown as row (row.crew.id)}
				<div>
					<div class="flex flex-wrap items-baseline justify-between gap-x-2">
						<div>
							<strong class="text-ink">{row.crew.name}</strong>
							<span class="ml-1.5 text-sm text-muted">
								{row.crew.lead} · {row.jobCount} {row.jobCount === 1 ? 'job' : 'jobs'}
							</span>
						</div>
						<div class="text-muted tabular-nums">
							<strong class="text-ink">{formatCurrency(row.totalRev)}</strong>
							<span class="ml-1 text-sm">({formatCurrency(row.doneRev)} completed)</span>
						</div>
					</div>
					<div class="mt-1.5 h-3 w-full overflow-hidden rounded-full border border-border bg-bg">
						<div
							class="h-full origin-left rounded-full bg-brand transition-transform duration-400 ease-[var(--ease-glide)]"
							style="transform: scaleX({row.pct / 100})"
						></div>
					</div>
				</div>
			{/each}
		</div>
	</section>

	<section class="cb-card px-4 sm:px-5">
		<div class="flex flex-wrap items-center justify-between gap-3 border-b border-border py-4">
			<div>
				<h2 class="text-lg font-bold text-ink">Completed jobs</h2>
				<p class="text-xs text-muted">{range.subtitle}</p>
			</div>
			<FilterPills options={filterOptions} bind:value={billingFilter} />
		</div>
		<div
			class="hidden gap-x-4 border-b border-border py-3 text-sm font-semibold text-muted lg:grid lg:grid-cols-[1.4fr_1.3fr_1fr_7rem_11rem]"
			aria-hidden="true"
		>
			<span>Work order</span>
			<span>Customer</span>
			<span>{demo.termSingular} and date</span>
			<span class="text-right">Amount</span>
			<span>Billing status</span>
		</div>
		<div class="divide-y divide-border">
			{#each filteredCompleted as job (job.id)}
				{const prop = $derived(demo.getProperty(job.propertyId))}
				{const crew = $derived(demo.getCrew(job.crewId))}
				<article
					class="grid grid-cols-1 items-center gap-x-4 gap-y-2 py-4 sm:grid-cols-[1fr_11rem] lg:grid-cols-[1.4fr_1.3fr_1fr_7rem_11rem]"
				>
					<button
						type="button"
						onclick={() => demo.openJobDrawer(job.id)}
						class="cursor-pointer text-left font-semibold text-brand"
					>
						<span class="underline">{job.jobNumber}</span>
						<span class="block text-ink">{job.title}</span>
					</button>
					<div class="sm:col-start-1 lg:col-start-auto">
						<p class="font-semibold">{prop?.customerName}</p>
						<p class="text-muted">{prop?.street}</p>
					</div>
					<div class="flex flex-wrap gap-x-3 text-muted sm:col-start-1 lg:col-start-auto lg:block">
						<p>{crew?.name ?? 'Unassigned'}</p>
						<time datetime={job.date}>{formatJobDate(job.date)}</time>
					</div>
					<strong
						class="tabular-nums sm:col-start-2 sm:row-start-1 sm:text-right lg:col-start-auto lg:row-start-auto"
					>
						{formatCurrency(job.amount)}
					</strong>
					<div
						class="min-w-0 sm:col-start-2 sm:row-start-2 sm:row-end-4 lg:col-start-auto lg:row-start-auto lg:row-end-auto"
					>
						<span class="cb-label mb-1 lg:hidden">Billing status</span>
						<FieldSelect
							label="Billing status for {job.jobNumber}"
							hideLabel
							options={billingOptions}
							value={job.billingStatus}
							onChange={(next) => demo.setJobBillingStatus(job.id, next)}
						/>
					</div>
				</article>
			{:else}
				<p class="py-8 text-center text-muted">
					{completedJobs.length
						? 'No jobs match this billing status.'
						: 'Completed jobs for this timeframe will appear here.'}
				</p>
			{/each}
		</div>
	</section>
</div>
