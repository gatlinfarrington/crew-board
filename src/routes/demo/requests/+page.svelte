<script lang="ts">
	import Badge from '#lib/components/ui/Badge.svelte';
	import FilterPills from '#lib/components/ui/FilterPills.svelte';
	import PageHeader from '#lib/components/ui/PageHeader.svelte';
	import StatusLinkBox from '#lib/components/ui/StatusLinkBox.svelte';
	import { demo } from '#lib/stores/demo.svelte.ts';
	import type { RequestStatus } from '#lib/types/fsm.ts';
	import { ArrowLeft, CalendarPlus, MapPin, Phone } from '@lucide/svelte';

	let filterTab = $state<'all' | RequestStatus>('all');
	let selectedRequestId = $state('');
	let showDetails = $state(false);

	let filterOptions = $derived([
		{ value: 'all' as const, label: 'All', count: demo.requests.length },
		{
			value: 'new' as const,
			label: 'New',
			count: demo.requests.filter((r) => r.status === 'new').length
		},
		{
			value: 'on_board' as const,
			label: 'On schedule',
			count: demo.requests.filter((r) => r.status === 'on_board').length
		}
	]);

	let filteredRequests = $derived(
		demo.requests.filter((r) => (filterTab === 'all' ? true : r.status === filterTab))
	);

	let activeRequest = $derived(
		filteredRequests.find((r) => r.id === selectedRequestId) ?? filteredRequests[0]
	);

	let linkedJob = $derived(demo.getJob(activeRequest?.linkedJobId ?? null));

	function addToSchedule() {
		if (!activeRequest || activeRequest.status !== 'new') return;
		const id = activeRequest.id;
		const job = demo.putRequestOnBoard(id);
		if (!job) return;
		selectedRequestId = id;
		if (filterTab === 'new') filterTab = 'all';
		demo.selectedDate = job.date;
		demo.openJobDrawer(job.id);
	}
</script>

<div class="space-y-4 [overflow-wrap:anywhere]">
	<PageHeader title="Requests">
		{#snippet actions()}
			<a href="/request" class="cb-btn cb-btn-secondary">Open request form</a>
		{/snippet}

		{#snippet toolbar()}
			<div class={showDetails && activeRequest ? 'hidden lg:block' : ''}>
				<FilterPills options={filterOptions} bind:value={filterTab} />
			</div>
			{#if showDetails && activeRequest}
				<button
					type="button"
					class="cb-btn cb-btn-secondary lg:hidden"
					onclick={() => {
						showDetails = false;
						requestAnimationFrame(() => document.getElementById('selected-request')?.focus());
					}}
				>
					<ArrowLeft class="size-4" /> Back to requests
				</button>
			{/if}
		{/snippet}
	</PageHeader>

	<div class="grid grid-cols-1 items-start gap-4 lg:grid-cols-12">
		<div class="min-w-0 space-y-2 lg:sticky lg:top-24 lg:col-span-5 lg:max-h-[calc(100dvh-8rem)] lg:overflow-y-auto lg:p-1 {showDetails && activeRequest ? 'hidden lg:block' : ''}">
			{#if filteredRequests.length === 0}
				<div class="cb-card p-6 text-center text-muted">
					{filterTab === 'new' ? 'No new requests.' : filterTab === 'on_board' ? 'No requests on the schedule.' : 'No requests yet.'}
				</div>
			{:else}
				{#each filteredRequests as req (req.id)}
					{const selected = $derived(activeRequest?.id === req.id)}
					<button
						type="button"
						id={selected ? 'selected-request' : undefined}
						aria-current={selected ? 'true' : undefined}
						onclick={() => {
							selectedRequestId = req.id;
							showDetails = true;
							requestAnimationFrame(() => document.getElementById('request-details')?.focus());
						}}
						class="w-full cursor-pointer rounded-2xl border p-4 text-left transition-colors {selected
							? 'border-brand bg-brand-soft/60 shadow-xs'
							: 'border-border bg-surface hover:bg-bg/60'}"
					>
						<div class="flex flex-wrap items-center justify-between gap-2">
							<span class="font-bold text-ink">{req.customerName}</span>
							{#if req.status === 'new'}
								<Badge tone="blue" compact>New</Badge>
							{:else}
								<Badge tone="green" compact>On schedule</Badge>
							{/if}
						</div>
						<div class="mt-1 font-medium text-ink">{req.serviceType}</div>
						<div class="mt-1 text-sm text-muted">
							{req.street}, {req.city} · {req.receivedAt}
						</div>
					</button>
				{/each}
			{/if}
		</div>

		<div class="min-w-0 lg:col-span-7 {showDetails ? '' : 'hidden lg:block'}">
			{#if activeRequest}
				<div class="cb-card p-4 sm:p-6">
					<div class="flex flex-wrap items-start justify-between gap-4 border-b border-border pb-4">
						<div>
							<div class="flex flex-wrap items-center gap-2">
								{#if activeRequest.status === 'new'}
									<Badge tone="blue">New</Badge>
								{:else}
									<Badge tone="green">On schedule</Badge>
								{/if}
								<span class="text-sm text-muted">Received {activeRequest.receivedAt}</span>
							</div>
							<h2 id="request-details" tabindex="-1" class="mt-2 scroll-mt-56 text-xl font-bold text-ink">
								{activeRequest.customerName}
							</h2>
							<div class="mt-1 font-semibold text-brand">{activeRequest.serviceType}</div>
						</div>

						{#if activeRequest.status === 'new'}
							<button
								type="button"
								onclick={addToSchedule}
								class="cb-btn cb-btn-primary"
							>
								<CalendarPlus class="h-4 w-4" />
								<span>Add to schedule</span>
							</button>
						{:else if linkedJob}
							<div class="flex flex-wrap gap-2">
								<button
									type="button"
									onclick={() => demo.openJobDrawer(linkedJob.id)}
									class="cb-btn cb-btn-secondary"
								>
									Open {linkedJob.jobNumber}
								</button>
								<a
									href="/demo/board"
									onclick={() => (demo.selectedDate = linkedJob.date)}
									class="cb-btn cb-btn-primary"
								>
									View schedule
								</a>
							</div>
						{/if}
					</div>

					<p class="mt-4 whitespace-pre-line text-ink">{activeRequest.description}</p>
					<div class="mt-5 grid grid-cols-1 gap-4 sm:grid-cols-2">
						<div>
							<h3 class="cb-label">Service address</h3>
							<div class="mt-1.5 flex items-start gap-1.5 text-ink">
								<MapPin class="mt-0.5 h-4 w-4 shrink-0 text-brand" />
								<span>{activeRequest.street}, {activeRequest.city}, AZ {activeRequest.zip}</span>
							</div>
							<a href="tel:{activeRequest.customerPhone.replace(/[^\d+]/g, '')}" class="mt-1 flex min-h-9 items-center gap-1.5 text-brand underline">
								<Phone class="h-3.5 w-3.5" />
								<span>{activeRequest.customerPhone}</span>
							</a>
							{#if activeRequest.customerEmail}
								<a class="block min-h-9 text-brand underline" href="mailto:{activeRequest.customerEmail}">{activeRequest.customerEmail}</a>
							{/if}
						</div>

						<div>
							<h3 class="cb-label">Preferred time</h3>
							<p class="mt-1.5 text-ink">{activeRequest.preferredWindow}</p>
							{#if activeRequest.accessNotes}
								<h3 class="cb-label mt-3">Access instructions</h3>
								<p class="mt-1 text-ink">{activeRequest.accessNotes}</p>
							{/if}
						</div>
					</div>

					<div class="mt-5 [&_a]:max-w-full [&_a]:whitespace-normal">
						{#key activeRequest.id}
							<StatusLinkBox
								href="/status/demo?request={activeRequest.id}"
								title="Customer status link"
								description="Share this link so the customer can follow the job."
							/>
						{/key}
					</div>
				</div>
			{/if}
		</div>
	</div>
</div>
