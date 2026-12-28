<script lang="ts">
	import FakeDataBadge from '#lib/components/FakeDataBadge.svelte';
	import StatusPill from '#lib/components/StatusPill.svelte';
	import ConfirmDialog from '#lib/components/ui/ConfirmDialog.svelte';
	import FieldSelect from '#lib/components/ui/FieldSelect.svelte';
	import { crewOptions, dateOptions } from '#lib/data/scheduleOptions.ts';
	import { demo, formatWindow } from '#lib/stores/demo.svelte.ts';
	import { googleMapsUrl } from '#lib/utils/browser.ts';
	import {
		ArrowLeft,
		CheckCircle2,
		MapPin,
		Navigation,
		Phone,
		Play,
		Send,
		Wrench
	} from '@lucide/svelte';

	let selectedCrewId = $state(demo.crews[0]?.id ?? 'crew-1');
	let noteInputs = $state<Record<string, string>>({});
	let reopen: ConfirmDialog;
	let pendingJobId = $state('');
	let pendingJob = $derived(demo.getJob(pendingJobId));

	function startJob(id: string, jobNumber: string) {
		demo.updateJob(
			id,
			{ status: 'in_progress', completedAt: undefined },
			`Saved — ${jobNumber} is in progress`
		);
	}

	let selectedCrew = $derived(demo.getCrew(selectedCrewId) ?? demo.crews[0]!);

	let crewJobs = $derived(
		demo.jobs
			.filter(
				(j) =>
					j.date === demo.selectedDate &&
					j.crewId === selectedCrewId &&
					j.status !== 'cancelled'
			)
			.sort((a, b) => a.startHour - b.startHour)
	);

	// Surface active & upcoming stops first so the field view opens straight onto "Mark done" / "Start job"
	let indexedJobs = $derived(crewJobs.map((job, idx) => ({ job, stopNumber: idx + 1 })));
	let activeStops = $derived(
		indexedJobs
			.filter(({ job }) => job.status !== 'done')
			.sort((a, b) => {
				if (a.job.status === 'in_progress' && b.job.status !== 'in_progress') return -1;
				if (b.job.status === 'in_progress' && a.job.status !== 'in_progress') return 1;
				return a.job.startHour - b.job.startHour;
			})
	);
	let completedStops = $derived(indexedJobs.filter(({ job }) => job.status === 'done'));

	let doneCount = $derived(completedStops.length);
	let progressPct = $derived(
		crewJobs.length === 0 ? 0 : Math.round((doneCount / crewJobs.length) * 100)
	);

	function submitFieldNote(jobId: string) {
		const text = noteInputs[jobId] ?? '';
		if (!text.trim()) return;
		demo.addFieldNote(jobId, text);
		noteInputs[jobId] = '';
	}
</script>

<!-- Slim Utility Bar (replaces full office pill nav) -->
<header class="sticky top-0 z-30 border-b border-border bg-surface/95 backdrop-blur-xs">
	<div class="mx-auto flex max-w-5xl flex-wrap items-center justify-between gap-2.5 px-3 py-2.5 sm:px-5">
		<a
			href="/demo/board"
			class="inline-flex min-h-10 items-center gap-1.5 rounded-full border border-border bg-bg px-3.5 py-1.5 text-sm font-semibold text-ink hover:border-brand-border hover:bg-brand-soft hover:text-brand"
		>
			<ArrowLeft class="size-4" aria-hidden="true" />
			<span>Back to office</span>
		</a>

		<div class="flex flex-1 flex-wrap items-center justify-end gap-2 sm:flex-none">
			<FieldSelect
				label={demo.termSingular}
				hideLabel
				bind:value={selectedCrewId}
				options={crewOptions(demo.crews)}
				class="min-w-[165px] flex-1 text-sm sm:w-52 sm:flex-none"
			/>
			<FieldSelect
				label="Date"
				hideLabel
				bind:value={demo.selectedDate}
				options={dateOptions(demo.selectedDate, true)}
				class="min-w-[135px] flex-1 text-sm sm:w-44 sm:flex-none"
			/>
			<div class="hidden sm:block">
				<FakeDataBadge />
			</div>
		</div>
	</div>
</header>

<!-- Desktop: Centered Mobile Device Frame (~408px); Mobile: Edge-to-Edge -->
<div class="sm:px-4 sm:py-6">
	<div
		class="mx-auto flex min-h-[calc(100dvh-60px)] flex-col bg-bg [overflow-wrap:anywhere]
			sm:min-h-[760px] sm:max-w-[408px] sm:overflow-hidden sm:rounded-[2.5rem] sm:border-[8px] sm:border-ink sm:shadow-2xl"
	>
		<!-- Subtle Phone Top Notch / Status Bar (desktop frame only) -->
		<div
			class="hidden items-center justify-between bg-surface px-6 pt-2.5 pb-1.5 text-[11px] font-semibold text-ink sm:flex"
			aria-hidden="true"
		>
			<span>9:41</span>
			<span class="h-4 w-20 rounded-full bg-ink"></span>
			<span>5G · 94%</span>
		</div>

		<!-- Mobile App Header -->
		<div class="border-b border-border bg-surface px-4 pt-3 pb-3.5">
			<div class="flex items-start justify-between gap-2">
				<div class="min-w-0">
					<p class="truncate text-xs font-semibold text-brand">{demo.settings.shopName}</p>
					<h1 class="truncate text-lg font-bold text-ink">{selectedCrew.name}</h1>
					<p class="truncate text-xs text-muted">
						{selectedCrew.members.join(' & ')} · {selectedCrew.truckNumber}
					</p>
				</div>
				{#if crewJobs.length}
					<span
						class="shrink-0 rounded-full bg-brand-soft px-2.5 py-1 text-xs font-bold text-brand tabular-nums"
						aria-live="polite"
					>
						{doneCount}/{crewJobs.length} done
					</span>
				{/if}
			</div>

			{#if crewJobs.length}
				<div class="mt-2.5 h-2 w-full overflow-hidden rounded-full bg-border">
					<div
						class="h-full origin-left rounded-full bg-brand transition-transform duration-400 ease-[var(--ease-glide)]"
						style="transform: scaleX({progressPct / 100})"
					></div>
				</div>
			{/if}
		</div>

		<!-- Crew Stop Cards -->
		<div class="flex-1 space-y-3 p-3 pb-10 sm:p-3.5">
			{#if crewJobs.length === 0}
				<div class="cb-card p-6 text-center text-sm text-muted">
					No stops for {selectedCrew.name} on this date.
				</div>
			{:else}
				{#snippet stopCard(job: (typeof crewJobs)[number], stopNumber: number)}
					{const prop = $derived(demo.getProperty(job.propertyId))}
					{const eqList = $derived(demo.equipment.filter((e) => job.equipmentIds.includes(e.id)))}
					<article
						class="cb-card p-4 {job.status === 'in_progress'
							? 'border-brand ring-1 ring-brand/20'
							: job.status === 'done'
								? 'bg-surface/80 opacity-90'
								: ''}"
					>
						<div class="flex items-center justify-between gap-2">
							<span class="text-xs font-bold text-brand">
								Stop {stopNumber} · {formatWindow(job.startHour, job.durationHours)}
							</span>
							<StatusPill status={job.status} compact />
						</div>

						<h2 class="mt-1.5 text-lg leading-snug font-bold text-ink">{job.title}</h2>

						{#if prop}
							<div class="mt-2 space-y-1 text-sm">
								<div class="flex items-start gap-2 font-semibold text-ink">
									<MapPin class="mt-0.5 size-4 shrink-0 text-brand" />
									<span>{prop.street}, {prop.city}, {prop.state} {prop.zip}</span>
								</div>
								<div class="flex flex-wrap items-center gap-x-2.5 text-ink">
									<span>{prop.customerName}</span>
									<a
										href="tel:{prop.customerPhone.replace(/[^\d+]/g, '')}"
										class="inline-flex min-h-9 items-center gap-1.5 font-semibold text-brand underline"
									>
										<Phone class="size-3.5 shrink-0" />
										{prop.customerPhone}
									</a>
								</div>
							</div>

							{#if prop.gateCode || prop.accessNotes}
								<div class="cb-card-muted mt-2.5 p-2.5 text-sm">
									{#if prop.gateCode}
										<p class="font-bold text-ink">Gate code: {prop.gateCode}</p>
									{/if}
									{#if prop.accessNotes}
										<p class="mt-0.5 text-xs text-muted">{prop.accessNotes}</p>
									{/if}
								</div>
							{/if}
						{/if}

						{#if job.crewNotes}
							<p class="mt-2.5 text-sm text-ink">
								<strong>Instructions:</strong> {job.crewNotes}
							</p>
						{/if}

						{#if eqList.length > 0}
							<div class="mt-2.5 flex flex-wrap gap-1.5">
								{#each eqList as eq (eq.id)}
									<span
										class="inline-flex items-center gap-1.5 rounded-full border border-amber-200 bg-amber-50 px-2.5 py-1 text-xs font-semibold text-amber-800"
									>
										<Wrench class="size-3.5 shrink-0" />
										{eq.assetTag}: {eq.name}
									</span>
								{/each}
							</div>
						{/if}

						<!-- Interactive Checklist -->
						{#if job.checklist.length > 0}
							<div class="mt-3 space-y-1.5">
								<h3 class="text-xs font-bold tracking-wide text-muted uppercase">Checklist</h3>
								{#each job.checklist as item (item.id)}
									<label class="cb-checkbox-row px-3 py-2 text-sm">
										<input
											type="checkbox"
											checked={item.done}
											onchange={() => demo.toggleChecklistItem(job.id, item.id)}
											class="size-5 shrink-0 rounded accent-brand"
										/>
										<span class="font-medium {item.done ? 'text-muted line-through' : 'text-ink'}">
											{item.label}
										</span>
									</label>
								{/each}
							</div>
						{/if}

						<!-- Primary Field Actions: Directions + Prominent Solid Burgundy CTA -->
						<div class="mt-3.5 grid grid-cols-2 gap-2">
							{#if prop}
								<a
									href={googleMapsUrl(prop.street, prop.city, prop.state, prop.zip)}
									target="_blank"
									rel="noopener noreferrer"
									class="cb-btn cb-btn-secondary min-h-12 w-full py-2.5"
								>
									<Navigation class="size-4 text-brand" />
									<span>Directions</span>
								</a>
							{/if}

							{#if job.status === 'in_progress'}
								<button
									type="button"
									onclick={() =>
										demo.updateJob(
											job.id,
											{ status: 'done' },
											`Saved — ${job.jobNumber} is complete`
										)}
									class="cb-btn cb-btn-primary min-h-12 w-full py-2.5 shadow-sm"
								>
									<CheckCircle2 class="size-4" />
									<span>Mark done</span>
								</button>
							{:else if job.status === 'done'}
								<button
									type="button"
									onclick={() => {
										pendingJobId = job.id;
										reopen.show();
									}}
									class="cb-btn cb-btn-subtle min-h-12 w-full py-2.5"
								>
									<Play class="size-4" />
									<span>Reopen job</span>
								</button>
							{:else}
								<button
									type="button"
									onclick={() => startJob(job.id, job.jobNumber)}
									class="cb-btn cb-btn-primary min-h-12 w-full py-2.5 shadow-sm"
								>
									<Play class="size-4" />
									<span>Start job</span>
								</button>
							{/if}
						</div>

						<!-- Field Notes -->
						<div class="mt-3.5 border-t border-border pt-3">
							<div class="flex items-baseline justify-between gap-2">
								<h3 class="text-xs font-bold tracking-wide text-muted uppercase">Field notes</h3>
								<span class="text-[11px] text-muted">Latest shown to customer</span>
							</div>
							{#if job.fieldNotes.length > 0}
								<ul class="mt-1.5 space-y-1">
									{#each job.fieldNotes as note, nIdx (nIdx)}
										<li class="rounded-lg bg-bg px-2.5 py-1.5 text-sm text-ink">{note}</li>
									{/each}
								</ul>
							{/if}
							<form
								class="mt-2 flex gap-1.5"
								onsubmit={(e) => {
									e.preventDefault();
									submitFieldNote(job.id);
								}}
							>
								<input
									bind:value={noteInputs[job.id]}
									type="text"
									aria-label="New note for {job.jobNumber}"
									placeholder="Add field note..."
									class="cb-input min-h-10 min-w-0 flex-1 py-1.5 text-sm"
								/>
								<button
									type="submit"
									disabled={!noteInputs[job.id]?.trim()}
									class="cb-btn cb-btn-dark cb-btn-sm min-h-10 px-3"
								>
									<Send class="size-3.5" />
									<span>Save</span>
								</button>
							</form>
						</div>
					</article>
				{/snippet}

				{#each activeStops as { job, stopNumber } (job.id)}
					{@render stopCard(job, stopNumber)}
				{/each}

				{#if completedStops.length > 0}
					<div class="pt-2">
						<p class="cb-section-label mb-2 px-1">
							Completed earlier ({completedStops.length})
						</p>
						<div class="space-y-3">
							{#each completedStops as { job, stopNumber } (job.id)}
								{@render stopCard(job, stopNumber)}
							{/each}
						</div>
					</div>
				{/if}
			{/if}

			<div class="flex justify-center pt-1 sm:hidden">
				<FakeDataBadge />
			</div>
		</div>
	</div>
</div>

<ConfirmDialog
	bind:this={reopen}
	title="Reopen {pendingJob?.jobNumber ?? 'job'}?"
	description="This job will move back to your active stops and leave the completed jobs list in Billing."
	confirm="Reopen job"
	onconfirm={() => {
		if (pendingJob) startJob(pendingJob.id, pendingJob.jobNumber);
	}}
/>
