<script lang="ts">
	import { page } from '$app/state';
	import FakeDataBadge from '#lib/components/FakeDataBadge.svelte';
	import Badge from '#lib/components/ui/Badge.svelte';
	import { demo, formatWindow } from '#lib/stores/demo.svelte.ts';
	import { formatJobDate } from '#lib/utils/format.ts';
	import { ArrowLeft, Calendar, CheckCircle2, Clock, MapPin, Phone, Truck } from '@lucide/svelte';

	let jobParam = $derived(page.url.searchParams.get('job'));
	let requestParam = $derived(page.url.searchParams.get('request'));

	let matchedRequest = $derived(
		jobParam === null && requestParam ? demo.requests.find((r) => r.id === requestParam) ?? null : null
	);

	let matchedJob = $derived.by(() => {
		if (jobParam !== null) return demo.getJob(jobParam);
		if (requestParam !== null) return demo.getJob(matchedRequest?.linkedJobId ?? null);
		return demo.getJob('job-tue-2') ?? demo.jobs[0];
	});

	let property = $derived(matchedJob ? demo.getProperty(matchedJob.propertyId) : undefined);
	let crew = $derived(matchedJob ? demo.getCrew(matchedJob.crewId) : undefined);

	let stepIndex = $derived.by(() => {
		if (!matchedJob) return 0;
		if (matchedJob.status === 'done') return 3;
		if (matchedJob.status === 'in_progress') return 2;
		return crew || matchedJob.status === 'needs_attention' ? 1 : 0;
	});

	let steps = $derived([
		{
			title: 'Request received',
			detail: 'The office still needs to confirm a time.'
		},
		{
			title: matchedJob?.status === 'needs_attention' ? 'Needs attention' : 'Scheduled',
			detail: matchedJob?.status === 'needs_attention'
				? 'Please call the office for an update.'
				: 'Your appointment is on the schedule.'
		},
		{
			title: 'In progress',
			detail: 'Work has started.'
		},
		{
			title: 'Completed',
			detail: 'The job is finished.'
		}
	]);
</script>

<main class="min-h-screen bg-bg px-3 pt-3 pb-16 text-ink [overflow-wrap:anywhere] sm:px-5 sm:pt-6">
	<div class="mx-auto mb-4 flex max-w-2xl flex-wrap items-center justify-between gap-x-3 text-sm text-muted">
		<a href="/demo/board" class="inline-flex min-h-11 items-center gap-1 font-semibold text-brand hover:underline">
			<ArrowLeft class="size-4" /> Back to schedule
		</a>
		<span>Customer view preview</span>
	</div>

	<div class="cb-card mx-auto max-w-2xl p-4 sm:p-8">
		<div class="flex flex-wrap items-start justify-between gap-4 border-b border-border pb-5">
			<div>
				<p class="font-semibold text-brand">{demo.settings.shopName}</p>
				<h1 class="mt-1 text-2xl font-bold sm:text-3xl">Service status</h1>
				{#if matchedJob || matchedRequest}
					<p class="mt-1 text-muted">
						{matchedJob ? `${matchedJob.jobNumber} · ${matchedJob.title}` : matchedRequest?.serviceType}
					</p>
				{/if}
			</div>
			<a href="tel:6025550100" class="cb-btn cb-btn-secondary">
				<Phone class="size-4 text-brand" />
				<span>Call (602) 555-0100</span>
			</a>
		</div>

		{#if !matchedJob && !matchedRequest}
			<h2 class="mt-5 text-lg font-bold">We couldn’t find this request.</h2>
			<p class="mt-1 text-muted">Check the link or call the office for an update.</p>
		{:else}
			<div class="mt-5 grid grid-cols-1 gap-3 sm:grid-cols-2">
				<div class="cb-card-muted p-4">
					<div class="cb-label flex items-center gap-1.5">
						<MapPin class="size-4 text-brand" />
						<span>Service address</span>
					</div>
					<div class="mt-1 font-semibold text-ink">
						{#if matchedRequest}
							{matchedRequest.street}, {matchedRequest.city}, AZ {matchedRequest.zip}
						{:else if property}
							{property.street}, {property.city}, {property.state} {property.zip}
						{/if}
					</div>
					<p class="mt-1 text-muted">{matchedRequest?.customerName ?? property?.customerName}</p>
				</div>

				<div class="cb-card-muted p-4">
					<div class="cb-label flex items-center gap-1.5">
						<Calendar class="size-4 text-brand" />
						<span>{stepIndex === 0 && matchedRequest ? 'Preferred time' : 'Appointment'}</span>
					</div>
					{#if matchedJob && stepIndex !== 0}
						<div class="mt-1 font-semibold text-ink">
							<time datetime={matchedJob.date}>{formatJobDate(matchedJob.date)}</time>
							· {formatWindow(matchedJob.startHour, matchedJob.durationHours)}
						</div>
						{#if crew}
							<div class="mt-1 flex items-center gap-1.5 text-muted">
								<Truck class="size-4" />
								<span>{crew.lead} ({crew.truckNumber})</span>
							</div>
						{/if}
					{:else}
						<p class="mt-1 font-semibold text-ink">{matchedRequest?.preferredWindow || 'Not confirmed'}</p>
					{/if}
				</div>
			</div>

			<section class="mt-6">
				<h2 class="text-lg font-bold">Progress</h2>
				<ol class="mt-3">
					{#each steps as step, idx (step.title)}
						{const completed = $derived(idx < stepIndex)}
						{const current = $derived(idx === stepIndex)}
						<li class="flex gap-3" aria-current={current ? 'step' : undefined}>
							<div class="flex shrink-0 flex-col items-center" aria-hidden="true">
								<div
									class="flex size-8 items-center justify-center rounded-full border-2 {completed
										? 'border-emerald-700 bg-emerald-700 text-white'
										: current
											? 'border-brand bg-brand-soft text-brand'
											: 'border-border bg-surface text-muted'}"
								>
									{#if completed || (current && idx === steps.length - 1)}
										<CheckCircle2 class="size-4" />
									{:else if current}
										<Clock class="size-4" />
									{:else}
										<span class="text-sm font-bold">{idx + 1}</span>
									{/if}
								</div>
								{#if idx < steps.length - 1}
									<div class="my-1 min-h-4 w-0.5 flex-1 {completed ? 'bg-emerald-600' : 'bg-border'}"></div>
								{/if}
							</div>

							<div class="pt-1 pb-3">
								<div class="flex flex-wrap items-center gap-2">
									<span class="font-bold {current ? 'text-brand' : completed ? 'text-ink' : 'text-muted'}">
										{step.title}
									</span>
									{#if current}<Badge tone="brand" compact>Current</Badge>{/if}
								</div>
								{#if current}
									<p class="mt-1 text-muted">{step.detail}</p>
								{/if}
							</div>
						</li>
					{/each}
				</ol>
			</section>

			{#if matchedJob && matchedJob.fieldNotes.length > 0}
				<div class="cb-card-muted mt-6 p-4">
					<h2 class="cb-label">Latest update</h2>
					<p class="mt-1 text-ink">{matchedJob.fieldNotes[matchedJob.fieldNotes.length - 1]}</p>
				</div>
			{/if}
		{/if}
	</div>

	<FakeDataBadge />
</main>
