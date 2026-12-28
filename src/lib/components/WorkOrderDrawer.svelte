<script lang="ts">
	import Modal from '#lib/components/ui/Modal.svelte';
	import StatusLinkBox from '#lib/components/ui/StatusLinkBox.svelte';
	import FieldSelect from '#lib/components/ui/FieldSelect.svelte';
	import { crewOptions, dateOptions, durationOptions, hourOptions } from '#lib/data/scheduleOptions.ts';
	import { demo, formatCurrency, STATUS_META } from '#lib/stores/demo.svelte.ts';
	import type { Job, JobStatus } from '#lib/types/fsm.ts';
	import { Check, Phone } from '@lucide/svelte';
	import { untrack } from 'svelte';

	let job = $derived(demo.activeJob);
	let property = $derived(job ? demo.getProperty(job.propertyId) : undefined);

	function draftFor(source: Job) {
		return {
			title: source.title,
			date: source.date,
			startHour: source.startHour,
			durationHours: source.durationHours,
			crewId: source.crewId,
			status: source.status,
			amount: source.amount,
			officeNotes: source.officeNotes,
			crewNotes: source.crewNotes,
			checklist: $state.snapshot(source.checklist),
			equipmentIds: [...source.equipmentIds]
		};
	}

	let draft = $state<ReturnType<typeof draftFor>>();
	let initial = $state('');
	let saved = $state(false);
	let newChecklistText = $state('');
	let dirty = $derived(!!draft && (!!newChecklistText.trim() || JSON.stringify(draft) !== initial));

	// Only switching jobs starts a new draft. Store updates must not reset the form.
	$effect(() => {
		const id = demo.activeJobId;
		const values = untrack(() => (id && job ? draftFor(job) : undefined));
		draft = values;
		initial = values ? JSON.stringify(values) : '';
		newChecklistText = '';
		saved = false;
	});

	function addChecklist() {
		const label = newChecklistText.trim();
		if (!draft || !label) return;
		draft.checklist.push({ id: `chk-${Date.now()}`, label, done: false });
		newChecklistText = '';
	}

	function saveChanges(event: SubmitEvent) {
		event.preventDefault();
		if (!job || !draft || !draft.title.trim()) return;
		addChecklist();
		draft.title = draft.title.trim();
		draft.amount ??= 0;
		demo.updateJob(job.id, $state.snapshot(draft), `Saved — ${job.jobNumber} updated`);
		initial = JSON.stringify(draft);
		saved = true;
	}

	const statuses: JobStatus[] = ['scheduled', 'in_progress', 'done', 'needs_attention', 'cancelled'];
	const statusOptions = statuses.map(value => ({ value, label: STATUS_META[value].label }));
</script>

<Modal
	open={!!job && !!property && !!draft}
	drawer
	title="Job {job?.jobNumber ?? ''}"
	subtitle={job?.tradeTag}
	{dirty}
	onclose={() => demo.closeJobDrawer()}
>
	{#if job && property && draft}
		<form id="edit-job" onsubmit={saveChanges} class="space-y-4 px-4 py-4 sm:px-6 sm:py-5">
			<section class="cb-card-muted p-4 wrap-anywhere">
				<h3 class="font-bold">{property.street}, {property.city}, {property.state} {property.zip}</h3>
				<div class="mt-1 flex flex-wrap items-center gap-x-3 gap-y-1">
					<span>{property.customerName}</span>
					<a class="inline-flex items-center gap-1.5 font-medium text-brand hover:underline" href="tel:{property.customerPhone}">
						<Phone class="h-4 w-4" /> {property.customerPhone}
					</a>
				</div>
				{#if property.gateCode || property.accessNotes}
					<p class="mt-2 text-sm text-muted">
						{#if property.gateCode}<strong class="text-ink">Gate: {property.gateCode}</strong>{/if}
						{property.accessNotes}
					</p>
				{/if}
				<a class="mt-3 inline-block text-sm font-semibold text-brand underline underline-offset-4" href="/demo/customers?property={property.id}">
					View address history
				</a>
			</section>

			<label class="block">
				<span class="cb-label">Job title</span>
				<input
					bind:value={draft.title}
					required
					pattern={'.*\\S.*'}
					title="Enter a job title."
					class="cb-input mt-1.5"
				/>
			</label>

			<div class="grid grid-cols-2 gap-3">
				<FieldSelect label="Status" bind:value={draft.status} options={statusOptions} class="col-span-2 sm:col-span-1" />
				<FieldSelect label={demo.termSingular} bind:value={draft.crewId} class="col-span-2 sm:col-span-1"
					options={[{ value: null, label: 'Unassigned' }, ...crewOptions(demo.crews)]} />
				<FieldSelect label="Date" bind:value={draft.date} options={dateOptions(job.date)} required class="col-span-2 sm:col-span-1" />

				<label class="col-span-2 min-w-0 sm:col-span-1">
					<span class="cb-label">Price ($)</span>
					<input type="number" inputmode="numeric" min="0" bind:value={draft.amount} class="cb-input mt-1.5" />
				</label>

				<FieldSelect label="Start time" bind:value={draft.startHour} options={hourOptions(job.startHour)} />
				<FieldSelect label="Duration" bind:value={draft.durationHours} options={durationOptions(job.durationHours)} />
			</div>

			<div class="divide-y divide-border border-y border-border">
				<details>
					<summary class="cursor-pointer py-3.5 font-semibold">
						Notes
						<span class="ml-1 text-sm font-normal text-muted">
							{#if job.fieldNotes.length}
								{job.fieldNotes.length} from the field
							{:else if draft.crewNotes || draft.officeNotes}
								Notes added
							{:else}
								None yet
							{/if}
						</span>
					</summary>
					<div class="space-y-3 pb-4">
						<label class="block">
							<span class="cb-label">{demo.termSingular} notes · printed and on mobile</span>
							<textarea bind:value={draft.crewNotes} rows="3" placeholder="Parking, gate code, materials to bring" class="cb-textarea mt-1.5"></textarea>
						</label>
						<label class="block">
							<span class="cb-label">Office notes · private</span>
							<textarea bind:value={draft.officeNotes} rows="3" placeholder="Billing contact, quote number" class="cb-textarea mt-1.5"></textarea>
						</label>
						{#if job.fieldNotes.length}
							<div class="cb-card-muted p-4">
								<h3 class="cb-label">Notes from the field</h3>
								<ul class="mt-1 list-disc space-y-1 pl-5 wrap-anywhere">
									{#each job.fieldNotes as note}
										<li>{note}</li>
									{/each}
								</ul>
							</div>
						{/if}
					</div>
				</details>

				<details>
					<summary class="cursor-pointer py-3.5 font-semibold">
						Checklist
						<span class="ml-1 text-sm font-normal text-muted">
							{draft.checklist.filter((item) => item.done).length} of {draft.checklist.length} done
						</span>
					</summary>
					<div class="space-y-2 pb-4">
						{#each draft.checklist as item (item.id)}
							<label class="cb-checkbox-row">
								<input type="checkbox" bind:checked={item.done} class="h-5 w-5 shrink-0 rounded accent-brand" />
								<span class="wrap-anywhere {item.done ? 'text-muted line-through' : ''}">{item.label}</span>
							</label>
						{/each}
						<div class="flex gap-2">
							<input
								bind:value={newChecklistText}
								onkeydown={(event) => {
									if (event.key === 'Enter' && !event.isComposing) {
										event.preventDefault();
										addChecklist();
									}
								}}
								aria-label="New checklist step"
								placeholder="New checklist step"
								class="cb-input min-w-0 flex-1"
							/>
							<button type="button" disabled={!newChecklistText.trim()} onclick={addChecklist} class="cb-btn cb-btn-subtle">
								Add step
							</button>
						</div>
					</div>
				</details>

				{#if demo.modules.equipment}
					<details>
						<summary class="cursor-pointer py-3.5 font-semibold">
							Equipment
							<span class="ml-1 text-sm font-normal text-muted">{draft.equipmentIds.length} assigned</span>
						</summary>
						<div class="grid gap-2 pb-4 sm:grid-cols-2">
							{#each demo.equipment as eq (eq.id)}
								<label class="cb-checkbox-row has-checked:border-brand-border has-checked:bg-brand-soft">
									<input type="checkbox" bind:group={draft.equipmentIds} value={eq.id} class="h-5 w-5 shrink-0 accent-brand" />
									<span class="wrap-anywhere">
										<span class="block font-medium">{eq.name}</span>
										<span class="text-sm text-muted">{eq.assetTag}</span>
									</span>
								</label>
							{/each}
						</div>
					</details>
				{/if}
			</div>

			{#if demo.features.customerLiveStatus}
				<StatusLinkBox
					href="/status/demo?job={job.id}"
					title="Customer status link"
					description="Share this link so {property.customerName} can check the job status.{dirty ? ' Save your changes first.' : ''}"
				/>
			{/if}
		</form>
	{/if}

	{#snippet footer(close)}
		{#if draft}
			<div class="mr-auto flex basis-full flex-wrap items-center justify-between gap-x-3 text-sm text-muted sm:basis-auto">
				<span>Total: <strong class="text-ink">{formatCurrency(draft.amount ?? 0)}</strong></span>
				<span role="status">
					{#if dirty}
						Unsaved changes
					{:else if saved}
						<span class="flex items-center gap-1 font-semibold text-emerald-700">
							<Check class="h-4 w-4" /> Saved
						</span>
					{/if}
				</span>
			</div>
			<button type="button" onclick={close} class="cb-btn cb-btn-secondary">Cancel</button>
			<button type="submit" form="edit-job" class="cb-btn cb-btn-primary">Save Changes</button>
		{/if}
	{/snippet}
</Modal>
