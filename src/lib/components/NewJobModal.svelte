<script lang="ts">
	import Modal from '#lib/components/ui/Modal.svelte';
	import FieldSelect from '#lib/components/ui/FieldSelect.svelte';
	import { TRADE_PRESETS } from '#lib/data/seed.ts';
	import { crewOptions, dateOptions, durationOptions, hourOptions } from '#lib/data/scheduleOptions.ts';
	import { demo } from '#lib/stores/demo.svelte.ts';
	import { untrack } from 'svelte';

	let preset = $derived(TRADE_PRESETS[demo.settings.tradePreset]);
	const hours = hourOptions();
	const durations = durationOptions();
	let addresses = $derived(demo.properties.map(prop => ({
		value: prop.id, label: prop.street, detail: `${prop.customerName} · ${prop.city}`
	})));

	function newDraft() {
		return {
			propertyId: demo.newJobPrefillPropertyId ?? '',
			address: { street: '', city: '', zip: '', customerName: '', customerPhone: '' },
			title: '',
			tradeTag: preset.sampleJobTypes[0] ?? preset.label,
			crewId: 'unassigned',
			date: demo.selectedDate,
			startHour: 9,
			durationHours: 2,
			amount: undefined as number | undefined,
			officeNotes: '',
			crewNotes: ''
		};
	}

	let draft = $state(newDraft());
	let initial = $state('');
	let dirty = $derived(JSON.stringify(draft) !== initial);
	let property = $derived(demo.getProperty(draft.propertyId));
	let adding = $state(false);
	let duplicate = $derived(adding && draft.address.zip.length >= 5 ? demo.findAddress(draft.address) : undefined);
	let titleInput: HTMLInputElement;
	let suggestionsOpen = $state(false);

	$effect(() => {
		if (!demo.newJobOpen) return;
		const defaults = untrack(newDraft);
		initial = JSON.stringify(defaults);
		draft = defaults;
		adding = false;
		suggestionsOpen = false;
	});

	function useTitle(sample: string) {
		draft.title = sample;
		draft.tradeTag = preset.label;
		suggestionsOpen = false;
		titleInput.focus();
	}

	function handleSubmit(event: SubmitEvent) {
		event.preventDefault();
		if ((!adding && !property) || duplicate || !draft.title.trim()) return;
		const { address, propertyId, ...fields } = draft;
		const created = demo.createJob({
			...fields,
			...(adding ? { address } : { propertyId }),
			crewId: draft.crewId === 'unassigned' ? null : draft.crewId,
			amount: draft.amount ?? 0
		});
		demo.selectedDate = created.date;
		demo.closeNewJobModal();
	}
</script>

<Modal
	open={demo.newJobOpen}
	title="New job"
	{dirty}
	onclose={() => demo.closeNewJobModal()}
>
	<form id="new-job" onsubmit={handleSubmit} class="space-y-4 px-4 py-4 sm:px-6 sm:py-5">
		<div>
			<div class="flex flex-wrap items-center justify-between gap-x-3">
				<h3 class="font-semibold">{adding ? 'New address' : 'Service address'}</h3>
				<button type="button" class="min-h-9 text-sm font-semibold text-brand underline underline-offset-4" onclick={() => adding = !adding}>
					{adding ? 'Choose a saved address' : 'Add a new address'}
				</button>
			</div>
			{#if adding}
				<div class="cb-card-muted mt-1 grid gap-3 p-3 sm:grid-cols-2">
					<p class="text-sm text-muted sm:col-span-2">Use sample details. Saving this job also adds the address to Customers.</p>
					<label class="sm:col-span-2">
						<span class="cb-label">Street address and unit</span>
						<input required pattern=".*\S.*" bind:value={draft.address.street} class="cb-input mt-1" />
					</label>
					<label>
						<span class="cb-label">City</span>
						<input required pattern=".*\S.*" bind:value={draft.address.city} class="cb-input mt-1" />
					</label>
					<label>
						<span class="cb-label">ZIP code</span>
						<input required inputmode="numeric" pattern={'[0-9]{5}(-[0-9]{4})?'} title="Use a ZIP code like 85016" bind:value={draft.address.zip} class="cb-input mt-1" />
					</label>
					{#if duplicate}
						<div class="sm:col-span-2" role="status">
							<p>This address is already saved for {duplicate.customerName}.</p>
							<button type="button" class="cb-btn cb-btn-secondary mt-2" onclick={() => {
								if (duplicate) draft.propertyId = duplicate.id;
								adding = false;
							}}>Use this address</button>
						</div>
					{:else}
						<label>
							<span class="cb-label">Customer name</span>
							<input required pattern=".*\S.*" bind:value={draft.address.customerName} class="cb-input mt-1" />
						</label>
						<label>
							<span class="cb-label">Phone number</span>
							<input required type="tel" pattern=".*[0-9].*" bind:value={draft.address.customerPhone} class="cb-input mt-1" />
						</label>
					{/if}
				</div>
			{:else}
				<FieldSelect label="Service address" hideLabel required placeholder="Choose an address"
					bind:value={draft.propertyId} initialFocus={!demo.newJobPrefillPropertyId}
					options={addresses} class="mt-1" />
				{#if property}
					<span class="mt-1 block text-sm text-muted">{property.customerName} · {property.city}</span>
				{/if}
			{/if}
		</div>

		<div>
			<label class="block">
				<span class="cb-label">Job title</span>
				<input
					bind:this={titleInput}
					bind:value={draft.title}
					data-initial-focus={demo.newJobPrefillPropertyId ? '' : undefined}
					required
					pattern={'.*\\S.*'}
					title="Enter a job title."
					placeholder="What needs to be done?"
					class="cb-input mt-1.5"
				/>
			</label>
			<details bind:open={suggestionsOpen}>
				<summary class="cursor-pointer pt-2 pb-1 text-sm font-semibold text-brand">Choose a common job title</summary>
				<div class="mt-1 flex flex-wrap gap-2">
					{#each preset.sampleJobTypes as sample (sample)}
						<button type="button" onclick={() => useTitle(sample)} class="cb-btn cb-btn-subtle cb-btn-sm text-left">
							{sample}
						</button>
					{/each}
				</div>
			</details>
		</div>

		<div class="grid grid-cols-2 gap-3 border-t border-border pt-4">
			<FieldSelect label={demo.termSingular} bind:value={draft.crewId} class="col-span-2 sm:col-span-1"
				options={[{ value: 'unassigned', label: 'Unassigned' }, ...crewOptions(demo.crews)]} />
			<FieldSelect label="Date" bind:value={draft.date} options={dateOptions(demo.selectedDate)} required class="col-span-2 sm:col-span-1" />
			<FieldSelect label="Start time" bind:value={draft.startHour} options={hours} />
			<FieldSelect label="Duration" bind:value={draft.durationHours} options={durations} />
		</div>

		<label class="block">
			<span class="cb-label">Estimate in dollars (optional)</span>
			<input type="number" inputmode="numeric" min="0" placeholder="0" bind:value={draft.amount} class="cb-input mt-1.5" />
		</label>

		<details class="border-t border-border">
			<summary class="cursor-pointer pt-3 pb-1 font-semibold">
				Notes <span class="font-normal text-muted">{draft.crewNotes || draft.officeNotes ? '· Added' : '(optional)'}</span>
			</summary>
			<label class="mt-3 block">
				<span class="cb-label">{demo.termSingular} notes · printed and on mobile</span>
				<textarea bind:value={draft.crewNotes} rows="2" placeholder="Parking, gate code, materials to bring" class="cb-textarea mt-1.5"></textarea>
			</label>
			<label class="mt-3 block">
				<span class="cb-label">Office notes · private</span>
				<textarea bind:value={draft.officeNotes} rows="2" placeholder="Billing contact, quote number" class="cb-textarea mt-1.5"></textarea>
			</label>
		</details>
	</form>

	{#snippet footer(close)}
		<button type="button" onclick={close} class="cb-btn cb-btn-secondary">Cancel</button>
		<button type="submit" form="new-job" disabled={!!duplicate || (!adding && !property)} class="cb-btn cb-btn-primary px-5">Save job</button>
	{/snippet}
</Modal>
