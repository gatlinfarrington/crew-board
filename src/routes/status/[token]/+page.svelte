<script lang="ts">
	import { page } from '$app/state';
	import Badge from '#lib/components/ui/Badge.svelte';
	import { ApiError, api, setActiveTenantSlug, unwrapApi } from '#lib/api/client.ts';
	import type { LivePublicJobStatus } from '#lib/stores/live.svelte.ts';
	import { formatJobDate, formatWindow } from '#lib/utils/format.ts';
	import { Calendar, CheckCircle2, ClipboardCheck, Clock, Phone, RefreshCw, Truck } from '@lucide/svelte';

	let token = $derived(page.params.token ?? '');
	let tenantQuery = $derived(page.url.searchParams.get('tenant'));

	let statusData = $state<LivePublicJobStatus | null>(null);
	let loading = $state(true);
	let errorMessage = $state<string | null>(null);

	async function loadStatus() {
		if (!token) return;
		loading = true;
		errorMessage = null;
		if (tenantQuery) setActiveTenantSlug(tenantQuery);
		try {
			const res = await api.GET('/api/v1/public/status/{token}', {
				params: { path: { token } }
			});
			statusData = unwrapApi(res);
		} catch (err) {
			statusData = null;
			errorMessage =
				err instanceof ApiError
					? err.detail
					: 'We could not load this live service status right now.';
		} finally {
			loading = false;
		}
	}

	$effect(() => {
		void loadStatus();
	});

	let stepIndex = $derived.by(() => {
		if (!statusData) return 0;
		switch (statusData.status) {
			case 'completed':
			case 'done':
				return 3;
			case 'in_progress':
				return 2;
			case 'en_route':
			case 'scheduled':
			case 'needs_attention':
				return 1;
			default:
				return 0;
		}
	});

	let steps = $derived([
		{ title: 'Request confirmed', detail: 'Your service order is logged with our dispatch desk.' },
		{
			title: statusData?.status === 'en_route' ? 'Crew on the way' : 'Scheduled',
			detail:
				statusData?.status === 'en_route'
					? 'Your assigned crew is heading to your location.'
					: 'Your service window is confirmed on the schedule.'
		},
		{ title: 'In progress', detail: 'Work is actively underway.' },
		{ title: 'Completed', detail: 'Service visit is complete.' }
	]);
</script>

<svelte:head>
	<title>{statusData ? `${statusData.jobNumber} Status — ${statusData.shopName}` : 'Live Service Status'}</title>
</svelte:head>

<main class="min-h-screen bg-bg px-3 pt-4 pb-16 text-ink [overflow-wrap:anywhere] sm:px-5 sm:pt-8">
	<div class="cb-card mx-auto max-w-2xl p-5 sm:p-8">
		{#if loading && !statusData}
			<p class="py-8 text-center text-muted" role="status">Loading live service status…</p>
		{:else if errorMessage || !statusData}
			<h1 class="text-2xl font-bold text-ink">Status link unavailable</h1>
			<p class="mt-2 text-muted">
				{errorMessage ?? 'This tracking link could not be found. Please check your link or call the office.'}
			</p>
			<div class="mt-5">
				<button type="button" onclick={() => void loadStatus()} class="cb-btn cb-btn-secondary">
					<RefreshCw class="size-4" aria-hidden="true" />
					<span>Try again</span>
				</button>
			</div>
		{:else}
			<div class="flex flex-wrap items-start justify-between gap-4 border-b border-border pb-5">
				<div>
					<p class="text-sm font-semibold text-brand">{statusData.shopName}</p>
					<h1 class="mt-1 text-2xl font-bold sm:text-3xl">Live service status</h1>
					<p class="mt-1 text-muted">
						{statusData.jobNumber} · {statusData.serviceLabel}
					</p>
				</div>
				{#if statusData.shopPhone}
					<a
						href="tel:{statusData.shopPhone.replace(/[^\d+]/g, '')}"
						class="cb-btn cb-btn-secondary"
					>
						<Phone class="size-4 text-brand" aria-hidden="true" />
						<span>Call {statusData.shopPhone}</span>
					</a>
				{/if}
			</div>

			<div class="mt-5 grid grid-cols-1 gap-3 sm:grid-cols-2">
				<div class="cb-card-muted p-4">
					<div class="cb-label flex items-center gap-1.5">
						<Calendar class="size-4 text-brand" aria-hidden="true" />
						<span>Appointment window</span>
					</div>
					<div class="mt-1.5 font-semibold text-ink">
						<time datetime={statusData.scheduledDate}>{formatJobDate(statusData.scheduledDate)}</time>
						· {formatWindow(statusData.startHour, statusData.durationHours)}
					</div>
					{#if statusData.crewFirstName || statusData.crewLabel}
						<div class="mt-1.5 flex items-center gap-1.5 text-sm text-muted">
							<Truck class="size-4" aria-hidden="true" />
							<span>
								{statusData.crewFirstName ?? statusData.crewLabel}
								{#if statusData.crewFirstName && statusData.crewLabel}
									({statusData.crewLabel})
								{/if}
							</span>
						</div>
					{/if}
				</div>

				<div class="cb-card-muted p-4">
					<div class="cb-label flex items-center gap-1.5">
						<ClipboardCheck class="size-4 text-brand" aria-hidden="true" />
						<span>Checklist progress</span>
					</div>
					<div class="mt-1.5 font-semibold text-ink tabular-nums">
						{#if statusData.checklistTotal > 0}
							{statusData.checklistDone} of {statusData.checklistTotal} steps complete
						{:else}
							Standard visit checklist
						{/if}
					</div>
					<p class="mt-1 text-sm text-muted">
						Updated live directly from your crew.
					</p>
				</div>
			</div>

			<section class="mt-6">
				<div class="flex items-center justify-between gap-2">
					<h2 class="text-lg font-bold">Progress</h2>
					<button
						type="button"
						onclick={() => void loadStatus()}
						class="cb-btn cb-btn-subtle cb-btn-sm"
					>
						<RefreshCw class="size-3.5" aria-hidden="true" />
						<span>Refresh status</span>
					</button>
				</div>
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
									{#if current}
										<Badge tone="brand" compact>Current</Badge>
									{/if}
								</div>
								{#if current}
									<p class="mt-1 text-sm text-muted">{step.detail}</p>
								{/if}
							</div>
						</li>
					{/each}
				</ol>
			</section>
		{/if}
	</div>
</main>
