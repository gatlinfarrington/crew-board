<script lang="ts">
	import FieldSelect from '#lib/components/ui/FieldSelect.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { crewOptions, dateOptions, hourOptions } from '#lib/data/scheduleOptions.ts';
	import { demo } from '#lib/stores/demo.svelte.ts';
	import { CalendarOff } from '@lucide/svelte';

	let {
		open,
		onclose
	}: {
		open: boolean;
		onclose: () => void;
	} = $props();

	let crewId = $state(demo.crews[0]?.id ?? 'crew-1');
	let memberName = $state<string>('__all__');
	let date = $state(demo.selectedDate);
	let fullDay = $state(false);
	let startHour = $state(12);
	let durationHours = $state(4);
	let reason = $state('');

	$effect(() => {
		if (open) {
			date = demo.selectedDate;
			crewId = demo.crews[0]?.id ?? 'crew-1';
			memberName = '__all__';
			fullDay = false;
			startHour = 12;
			durationHours = 4;
			reason = '';
		}
	});

	let selectedCrew = $derived(demo.getCrew(crewId) ?? demo.crews[0]);

	let memberOptions = $derived([
		{ value: '__all__', label: `Whole ${demo.termSingular.toLowerCase()}` },
		...(selectedCrew?.members.map((m) => ({ value: m, label: m })) ?? [])
	]);

	$effect(() => {
		if (memberName !== '__all__' && !selectedCrew?.members.includes(memberName)) {
			memberName = '__all__';
		}
	});

	const blockDurationOptions = [1, 2, 3, 4, 5, 6, 8].map((value) => ({
		value,
		label: `${value} ${value === 1 ? 'hour' : 'hours'}`
	}));

	function handleSubmit(e: SubmitEvent) {
		e.preventDefault();
		demo.addTimeOff({
			crewId,
			memberName: memberName === '__all__' ? null : memberName,
			date,
			startHour: fullDay ? 6 : startHour,
			durationHours: fullDay ? 12 : Math.min(durationHours, 18 - startHour),
			reason: reason.trim() || 'Time off'
		});
		onclose();
	}
</script>

<Modal
	{open}
	title="Add time off"
	subtitle="Block out a {demo.termSingular.toLowerCase()} or member on the schedule."
	maxWidthClass="max-w-lg"
	{onclose}
>
	<form id="add-time-off" onsubmit={handleSubmit} class="space-y-4 px-4 py-4 sm:px-6 sm:py-5">
		<div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
			<FieldSelect
				label={demo.termSingular}
				bind:value={crewId}
				options={crewOptions(demo.crews)}
			/>
			<FieldSelect
				label="Who is unavailable?"
				bind:value={memberName}
				options={memberOptions}
			/>
		</div>

		<FieldSelect
			label="Date"
			bind:value={date}
			options={dateOptions(date)}
		/>

		<label class="cb-checkbox-row">
			<input type="checkbox" bind:checked={fullDay} />
			<span class="font-medium text-ink">All day (6:00 AM – 6:00 PM)</span>
		</label>

		{#if !fullDay}
			<div class="grid grid-cols-2 gap-3">
				<FieldSelect
					label="Start time"
					bind:value={startHour}
					options={hourOptions(startHour)}
				/>
				<FieldSelect
					label="Duration"
					bind:value={durationHours}
					options={blockDurationOptions}
				/>
			</div>
		{/if}

		<label class="block">
			<span class="cb-label">Reason (optional)</span>
			<input
				bind:value={reason}
				type="text"
				placeholder="e.g., Doctor appointment, PTO, Truck maintenance"
				class="cb-input mt-1.5"
			/>
		</label>
	</form>

	{#snippet footer(requestClose)}
		<button type="button" onclick={requestClose} class="cb-btn cb-btn-secondary">Cancel</button>
		<button type="submit" form="add-time-off" class="cb-btn cb-btn-primary">
			<CalendarOff class="size-4" aria-hidden="true" />
			<span>Save time off</span>
		</button>
	{/snippet}
</Modal>
