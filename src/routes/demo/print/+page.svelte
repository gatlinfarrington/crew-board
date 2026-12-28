<script lang="ts">
	import PageHeader from '#lib/components/ui/PageHeader.svelte';
	import FieldSelect from '#lib/components/ui/FieldSelect.svelte';
	import { crewOptions, dateOptions } from '#lib/data/scheduleOptions.ts';
	import { DEMO_DATES } from '#lib/data/seed.ts';
	import { demo, formatWindow } from '#lib/stores/demo.svelte.ts';
	import { ArrowLeft, Printer } from '@lucide/svelte';

	let selectedCrewId = $state<string>('all');

	let dateMeta = $derived(DEMO_DATES.find((d) => d.iso === demo.selectedDate) ?? DEMO_DATES[1]);

	let visibleCrews = $derived(
		selectedCrewId === 'all' ? demo.crews : demo.crews.filter((c) => c.id === selectedCrewId)
	);

	function stopsForCrew(crewId: string) {
		return demo.jobs
			.filter((j) => j.date === demo.selectedDate && j.crewId === crewId)
			.sort((a, b) => a.startHour - b.startHour);
	}
</script>

<div class="space-y-5 [overflow-wrap:anywhere]">
	<div class="print:hidden">
		<PageHeader title="Print {demo.termSingular.toLowerCase()} sheets">
			{#snippet actions()}
				<a href="/demo/board" class="cb-btn cb-btn-secondary">
					<ArrowLeft class="h-4 w-4" />
					<span>Back to schedule</span>
				</a>
			{/snippet}
			{#snippet toolbar()}
				<div class="grid grid-cols-1 items-end gap-3 sm:grid-cols-2 lg:grid-cols-[minmax(0,19rem)_minmax(0,16rem)_auto_1fr]">
					<FieldSelect label={demo.termSingular} bind:value={selectedCrewId}
						options={[{ value: 'all', label: `All ${demo.termPlural.toLowerCase()} (${demo.crews.length})` }, ...crewOptions(demo.crews)]} />
					<FieldSelect label="Date" bind:value={demo.selectedDate} options={dateOptions()} />
					<button type="button" onclick={() => window.print()} class="cb-btn cb-btn-primary">
						<Printer class="size-4" />
						<span>Print {visibleCrews.length} {visibleCrews.length === 1 ? 'sheet' : 'sheets'}</span>
					</button>
					<a href="/demo/settings" class="cb-btn cb-btn-subtle text-brand lg:justify-self-start">Print settings</a>
				</div>
			{/snippet}
		</PageHeader>
	</div>

	<!-- US-Letter Paper Sheets -->
	<div class="space-y-8 print:space-y-0">
		{#each visibleCrews as crew (crew.id)}
			{const stops = $derived(stopsForCrew(crew.id))}
			<section
				class="print-sheet mx-auto max-w-[8.5in] rounded-xl border border-border bg-surface p-3 text-black sm:p-6 print:max-w-none print:rounded-none print:p-2"
			>
				<!-- Sheet Header -->
				<div class="flex flex-wrap items-start justify-between gap-3 border-b-2 border-black pb-4 print:break-after-avoid print:pb-1">
					<div>
						<div class="text-sm font-bold">
							{demo.settings.shopName} · Daily route
						</div>
						<h2 class="mt-1 text-2xl font-extrabold">
							{demo.termSingular}: {crew.name}
						</h2>
						<div class="mt-1 text-sm">
							<strong>Members:</strong> {crew.members.join(', ')} · <strong>Vehicle:</strong>
							{crew.truckNumber}
						</div>
					</div>
					<div class="sm:text-right">
						<div class="text-base font-bold">{dateMeta.label}</div>
						<div class="mt-0.5 text-sm">
							Stops: <strong>{stops.length}</strong>
						</div>
						<div class="mt-0.5 text-sm">Office: (602) 555-0100</div>
					</div>
				</div>

				<!-- Stops List -->
				{#if stops.length === 0}
					<div class="py-12 text-center text-sm">
						No stops assigned to {crew.name} for {dateMeta.label}.
					</div>
				{:else}
					<div class="mt-4 space-y-4 print:mt-2 print:space-y-2">
						{#each stops as job, idx (job.id)}
							{const prop = $derived(demo.getProperty(job.propertyId))}
							{const eqList = $derived(
								demo.equipment.filter((e) => job.equipmentIds.includes(e.id))
							)}
							<article class="rounded-lg border border-black p-3 sm:p-4 print:break-inside-avoid print:px-2 print:py-1">
								<div
									class="flex flex-wrap items-baseline justify-between gap-2 border-b border-black/30 pb-2 print:pb-1"
								>
									<div class="flex flex-wrap items-baseline gap-2">
										<span class="inline-block rounded border border-black px-2 py-0.5 text-sm font-bold">
											Stop {idx + 1}
										</span>
										<span class="text-base font-extrabold">
											{formatWindow(job.startHour, job.durationHours)}
										</span>
										<span class="text-sm font-bold">{job.jobNumber}</span>
									</div>
									<span class="text-sm font-semibold"><span class="hidden print:inline">{crew.name.split(' (')[0]} ·&nbsp;</span>{job.tradeTag}</span>
								</div>

								<div class="mt-2.5 grid grid-cols-1 gap-3 sm:grid-cols-2 print:mt-1 print:grid-cols-[1.3fr_1fr]">
									<div>
										<div class="text-base font-bold">{job.title}</div>
										<div class="mt-1 text-sm font-semibold">
											{prop?.street}, {prop?.city}, {prop?.state} {prop?.zip}
										</div>
										<div class="mt-0.5 text-sm">
											Customer: <strong>{prop?.customerName}</strong>
											{#if demo.settings.printFields.showCustomerPhone}
												· {prop?.customerPhone}
											{/if}
										</div>
									</div>

									{#if demo.settings.printFields.showGateNotes && prop && (prop.gateCode || prop.accessNotes)}
										<div class="rounded border border-black/40 p-2.5 text-sm print:p-1">
											{#if prop.gateCode}<p><strong>Gate code:</strong> {prop.gateCode}</p>{/if}
											{#if prop.accessNotes}<p>{prop.accessNotes}</p>{/if}
										</div>
									{/if}
								</div>

								{#if job.crewNotes}
									<div
										class="mt-3 rounded border border-black/40 bg-neutral-100 p-2.5 text-sm print:mt-1 print:bg-white print:p-1"
									>
										<strong>Instructions:</strong> {job.crewNotes}
									</div>
								{/if}

								<div class="mt-3 grid grid-cols-1 gap-4 sm:grid-cols-2 print:mt-1">
									{#if demo.settings.printFields.showChecklist && job.checklist.length > 0}
										<div>
											<div class="text-sm font-bold">Work checklist</div>
											<ul class="mt-1.5 space-y-1.5 text-sm print:mt-1 print:space-y-0.5">
												{#each job.checklist as item (item.id)}
													<li class="flex items-start gap-2">
														<span
															class="mt-0.5 inline-block h-4 w-4 shrink-0 border border-black text-center text-xs leading-3.5 font-bold"
														>
															{item.done ? '✓' : ''}
														</span>
														<span>{item.label}</span>
													</li>
												{/each}
											</ul>
										</div>
									{/if}

									{#if demo.settings.printFields.showEquipment}
										<div>
											<div class="text-sm font-bold">Equipment</div>
											{#if eqList.length === 0}
												<p class="mt-1 text-sm">Standard tools only.</p>
											{:else}
												<ul class="mt-1.5 space-y-1 text-sm">
													{#each eqList as eq (eq.id)}
														<li class="flex items-center gap-2">
															<span class="inline-block h-4 w-4 shrink-0 border border-black"></span>
															<span><strong>{eq.assetTag}</strong> — {eq.name}</span>
														</li>
													{/each}
												</ul>
											{/if}
										</div>
									{/if}
								</div>

								{#if demo.settings.printFields.showSignatureBox}
									<div class="mt-4 grid grid-cols-1 gap-3 border-t border-black/40 pt-3 sm:grid-cols-12 print:mt-1 print:break-inside-avoid print:pt-1">
										<div class="sm:col-span-7">
											<div class="text-sm font-bold">Field notes and materials</div>
											<div class="mt-1 h-14 rounded border border-dashed border-black/60 print:h-10"></div>
										</div>
										<div class="sm:col-span-5">
											<div class="text-sm font-bold">Customer signature and time</div>
											<div class="mt-1 flex h-14 items-end gap-2 rounded border border-black/60 px-2 pb-1 text-xs print:h-10">
												<span class="flex-1 border-t border-black">Signature</span>
												<span class="w-1/3 border-t border-black">Time</span>
											</div>
										</div>
									</div>
								{/if}
							</article>
						{/each}
					</div>
				{/if}
			</section>
		{/each}
	</div>
</div>

<style>
	@media print {
		.print-sheet .text-sm,
		.print-sheet .text-base {
			line-height: 1.2;
		}
		.print-sheet .text-sm {
			font-size: 10pt;
		}
	}
</style>
