<script lang="ts">
	import FieldSelect from '#lib/components/ui/FieldSelect.svelte';
	import { crewOptions } from '#lib/data/scheduleOptions.ts';
	import FilterPills from '#lib/components/ui/FilterPills.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import PageHeader from '#lib/components/ui/PageHeader.svelte';
	import { demo } from '#lib/stores/demo.svelte.ts';
	import type { EquipmentItem, EquipmentStatus } from '#lib/types/fsm.ts';
	import { Truck, Warehouse } from '@lucide/svelte';

	let statusFilter = $state<'all' | EquipmentStatus>('all');
	let checkoutModalItem = $state<EquipmentItem | null>(null);
	let checkoutCrewId = $state('');
	let checkoutJobId = $state<string>('none');

	let availableCount = $derived(demo.equipment.filter((e) => e.status === 'available').length);
	let checkedOutCount = $derived(demo.equipment.filter((e) => e.status === 'checked_out').length);

	let filterOptions = $derived([
		{ value: 'all' as const, label: 'All', count: demo.equipment.length },
		{ value: 'available' as const, label: 'At shop', count: availableCount },
		{ value: 'checked_out' as const, label: 'Out', count: checkedOutCount }
	]);

	let filteredEquipment = $derived(
		demo.equipment.filter((eq) => (statusFilter === 'all' ? true : eq.status === statusFilter))
	);

	let jobsForSelectedCrew = $derived(
		demo.jobs.filter((j) => j.crewId === checkoutCrewId && j.status !== 'done')
			.map(job => ({
				value: job.id,
				label: `${job.jobNumber} · ${demo.getProperty(job.propertyId)?.street ?? job.title}`,
				detail: job.title
			}))
	);

	function openCheckout(item: EquipmentItem) {
		checkoutModalItem = item;
		checkoutCrewId = '';
		checkoutJobId = 'none';
	}

	function confirmCheckout(e: SubmitEvent) {
		e.preventDefault();
		if (!checkoutModalItem || !demo.getCrew(checkoutCrewId)) return;
		demo.checkOutEquipment(
			checkoutModalItem.id,
			checkoutCrewId,
			checkoutJobId === 'none' ? null : checkoutJobId
		);
		checkoutModalItem = null;
	}
</script>

<div class="space-y-4 [overflow-wrap:anywhere]">
	<PageHeader title="Equipment">
		{#snippet toolbar()}
			<FilterPills options={filterOptions} bind:value={statusFilter} />
		{/snippet}
	</PageHeader>

	<div class="cb-card divide-y divide-border">
		<div class="hidden grid-cols-[1.3fr_1fr_10rem] gap-6 rounded-t-2xl bg-bg/60 px-6 py-3 text-sm font-semibold text-muted md:grid">
			<span>Item</span><span>Where it is</span><span class="text-right">Last update</span>
		</div>
		{#each filteredEquipment as eq (eq.id)}
			{const crew = $derived(demo.getCrew(eq.assignedCrewId))}
			{const job = $derived(demo.getJob(eq.assignedJobId))}
			{const prop = $derived(job ? demo.getProperty(job.propertyId) : undefined)}
			<article class="grid min-w-0 items-center gap-4 p-4 sm:p-6 md:grid-cols-[1.3fr_1fr_10rem] md:gap-6">
				<div>
					<h2 class="text-lg font-bold">{eq.name}</h2>
					<p class="mt-0.5 text-sm text-muted">{eq.assetTag} · {eq.category}</p>
					{#if eq.notes}<p class="mt-1.5 text-[15px]">{eq.notes}</p>{/if}
				</div>
				<div class="flex items-start gap-3">
					{#if eq.status === 'checked_out'}
						<Truck class="mt-0.5 size-5 shrink-0 text-brand" />
						<div>
							<p class="font-semibold">{crew ? `With ${crew.name}` : 'Checked out'}</p>
							<p class="mt-0.5 text-[15px] text-muted">{crew ? `${crew.lead} · ${crew.truckNumber}` : 'No assignment recorded'}</p>
							{#if job && prop}
								<button type="button" onclick={() => demo.openJobDrawer(job.id)}
									class="min-h-9 text-left text-[15px] font-medium text-brand underline underline-offset-4">
									{job.jobNumber} · {prop.street}, {prop.city}
								</button>
							{/if}
						</div>
					{:else}
						<Warehouse class="mt-0.5 size-5 shrink-0 text-muted" />
						<div>
							<p class="font-semibold">At the shop</p>
							<p class="mt-0.5 text-[15px] text-muted">Ready for pickup</p>
						</div>
					{/if}
				</div>

				<div class="flex flex-wrap items-center justify-between gap-2 md:flex-col md:items-end">
					<span class="text-sm text-muted">{eq.lastUpdated}</span>
					{#if eq.status === 'available'}
						<button
							type="button"
							onclick={() => openCheckout(eq)}
							aria-label="Check out {eq.name} ({eq.assetTag})"
							class="cb-btn cb-btn-secondary text-brand sm:min-w-36"
						>
							<span>Check out</span>
						</button>
					{:else}
						<button
							type="button"
							onclick={() => demo.returnEquipment(eq.id)}
							aria-label="Return to shop: {eq.name} ({eq.assetTag})"
							class="cb-btn cb-btn-subtle sm:min-w-36"
						>
							<span>Return to shop</span>
						</button>
					{/if}
				</div>
			</article>
		{:else}
			<p class="cb-card p-5 text-center text-muted md:col-span-2">
				{statusFilter === 'available' ? 'No equipment is available.' : statusFilter === 'checked_out' ? 'Nothing is checked out.' : 'No equipment yet.'}
			</p>
		{/each}
	</div>
</div>

<Modal
	open={checkoutModalItem !== null}
	title="Check out equipment"
	subtitle={checkoutModalItem ? `${checkoutModalItem.assetTag} · ${checkoutModalItem.name}` : ''}
	maxWidthClass="max-w-md"
	onclose={() => (checkoutModalItem = null)}
>
	<form onsubmit={confirmCheckout} class="min-w-0 space-y-4 p-4 sm:p-5">
		<FieldSelect label={demo.termSingular} placeholder="Choose a {demo.termSingular.toLowerCase()}"
			initialFocus required bind:value={checkoutCrewId} options={crewOptions(demo.crews)}
			onChange={() => checkoutJobId = 'none'} />
		<FieldSelect label="Job (optional)" bind:value={checkoutJobId} disabled={!checkoutCrewId}
			options={[{ value: 'none', label: 'No specific job' }, ...jobsForSelectedCrew]} />

		<div class="flex flex-wrap justify-end gap-2 border-t border-border pt-4">
			<button
				type="button"
				onclick={() => (checkoutModalItem = null)}
				class="cb-btn cb-btn-secondary"
			>
				Cancel
			</button>
			<button type="submit" disabled={!checkoutCrewId} class="cb-btn cb-btn-primary">Check out</button>
		</div>
	</form>
</Modal>
