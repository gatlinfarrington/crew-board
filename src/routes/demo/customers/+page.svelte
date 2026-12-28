<script lang="ts">
	import { page } from '$app/state';
	import StatusPill from '#lib/components/StatusPill.svelte';
	import Badge from '#lib/components/ui/Badge.svelte';
	import PageHeader from '#lib/components/ui/PageHeader.svelte';
	import FieldSelect from '#lib/components/ui/FieldSelect.svelte';
	import { demo, formatCurrency, formatWindow } from '#lib/stores/demo.svelte.ts';
	import { formatJobDate } from '#lib/utils/format.ts';
	import { ArrowLeft, CalendarPlus, Phone, Save, Search } from '@lucide/svelte';

	let searchQuery = $state('');
	let selectedCity = $state('All');
	let selectedPropertyId = $state('');
	let showDetails = $state(false);
	let searchInput: HTMLInputElement;
	let linkedPropertyId = $derived(demo.getProperty(page.url.searchParams.get('property') ?? '')?.id);

	$effect(() => {
		if (linkedPropertyId) {
			searchQuery = '';
			selectedCity = 'All';
			selectedPropertyId = linkedPropertyId;
			showDetails = true;
		}
	});

	let cities = $derived([...new Set(demo.properties.map((p) => p.city))].sort());
	let query = $derived(searchQuery.trim().toLowerCase());
	let digits = $derived(/^[\d\s()+.-]+$/.test(query) ? query.replace(/\D/g, '') : '');

	let filteredProperties = $derived(
		demo.properties.filter((p) => {
			if (selectedCity !== 'All' && p.city !== selectedCity) return false;
			if (!query) return true;
			return (
				`${p.street} ${p.city} ${p.state} ${p.zip}`.toLowerCase().includes(query) ||
				p.customerName.toLowerCase().includes(query) ||
				(digits && p.customerPhone.replace(/\D/g, '').includes(digits))
			);
		})
	);

	let activeProperty = $derived(
		filteredProperties.find((p) => p.id === selectedPropertyId) ?? filteredProperties[0]
	);

	let activeHistory = $derived(activeProperty ? demo.getJobsForProperty(activeProperty.id) : []);

	let drafts = $state<Record<string, { gateCode: string; accessNotes: string }>>({});
	let draft = $derived(activeProperty && (drafts[activeProperty.id] ?? activeProperty));

	function editAccess(field: 'gateCode' | 'accessNotes', value: string) {
		if (!activeProperty || !draft) return;
		const next = { gateCode: draft.gateCode, accessNotes: draft.accessNotes, [field]: value };
		if (next.gateCode === activeProperty.gateCode && next.accessNotes === activeProperty.accessNotes) {
			delete drafts[activeProperty.id];
		} else {
			drafts[activeProperty.id] = next;
		}
	}

	function savePropertyNotes(e: SubmitEvent) {
		e.preventDefault();
		if (!activeProperty || !draft) return;
		demo.updatePropertyAccess(activeProperty.id, draft.gateCode, draft.accessNotes);
		delete drafts[activeProperty.id];
	}
</script>

<div class="space-y-4 [overflow-wrap:anywhere]">
	<PageHeader
		title="Customers"
		badge="{filteredProperties.length} of {demo.properties.length} addresses"
	>
		{#snippet toolbar()}
			<div class="grid gap-3 sm:grid-cols-[1fr_14rem]">
				<div class="relative min-w-0">
					<Search
						class="pointer-events-none absolute top-1/2 left-3.5 h-4 w-4 -translate-y-1/2 text-muted"
					/>
					<input
						bind:this={searchInput}
						bind:value={searchQuery}
						oninput={() => (showDetails = false)}
						type="search"
						aria-label="Search by address, name or phone"
						placeholder="Address, name or phone"
						class="cb-input-search py-2.5 pl-10"
					/>
				</div>

				<FieldSelect label="Filter by city" hideLabel bind:value={selectedCity} onChange={() => showDetails = false}
					options={[{ value: 'All', label: 'All cities' }, ...cities.map(value => ({ value, label: value }))]} />
			</div>
		{/snippet}
	</PageHeader>

	<div class="grid grid-cols-1 items-start gap-4 lg:grid-cols-12">
		<div class="min-w-0 space-y-2 lg:sticky lg:top-24 lg:col-span-5 lg:max-h-[calc(100dvh-8rem)] lg:overflow-y-auto lg:p-1 {showDetails && activeProperty ? 'hidden lg:block' : ''}">
			{#if filteredProperties.length === 0}
				<div class="cb-card p-5 text-center text-muted">
					<p>No matching customers.</p>
					<button
						type="button"
						class="cb-btn cb-btn-secondary mt-3"
						onclick={() => {
							searchQuery = '';
							selectedCity = 'All';
							searchInput.focus();
						}}
					>
						Clear filters
					</button>
				</div>
			{:else}
				{#each filteredProperties as prop (prop.id)}
					{const jobs = $derived(demo.getJobsForProperty(prop.id))}
					{const selected = $derived(activeProperty?.id === prop.id)}
					<button
						type="button"
						id={selected ? 'selected-customer' : undefined}
						aria-current={selected ? 'true' : undefined}
						onclick={() => {
							selectedPropertyId = prop.id;
							showDetails = true;
							requestAnimationFrame(() => document.getElementById('customer-details')?.focus());
						}}
						class="w-full cursor-pointer rounded-2xl border p-4 text-left transition-colors {selected
							? 'border-brand bg-brand-soft/60 shadow-xs'
							: 'border-border bg-surface hover:border-brand/40 hover:bg-bg/60'}"
					>
						<div class="flex flex-wrap items-start justify-between gap-2">
							<div class="min-w-0">
								<div class="text-base font-bold text-ink">{prop.street}</div>
								<div class="mt-0.5 text-sm text-muted">
									{prop.city}, {prop.state} {prop.zip} · {prop.propertyType}
								</div>
							</div>
							<Badge tone="neutral" compact>
								{jobs.length} job{jobs.length === 1 ? '' : 's'}
							</Badge>
						</div>

						<div class="mt-2 flex flex-wrap items-center justify-between gap-x-2">
							<span class="font-medium text-ink">{prop.customerName}</span>
							<span class="text-muted">{prop.customerPhone}</span>
						</div>
						{#if drafts[prop.id]}<span class="text-sm font-semibold text-brand">Unsaved changes</span>{/if}
					</button>
				{/each}
			{/if}
		</div>

		<div class="min-w-0 lg:col-span-7 {showDetails ? '' : 'hidden lg:block'}">
			{#if activeProperty && draft}
				<div class="cb-card space-y-4 p-4 sm:p-6">
					<button
						type="button"
						class="cb-btn cb-btn-secondary lg:hidden"
						onclick={() => {
							showDetails = false;
							requestAnimationFrame(() => document.getElementById('selected-customer')?.focus());
						}}
					>
						<ArrowLeft class="size-4" /> Back to customers
					</button>
					<div class="flex flex-wrap items-start justify-between gap-4 border-b border-border pb-4">
						<div>
							<h2 id="customer-details" tabindex="-1" class="scroll-mt-48 text-xl font-bold text-ink">
								{activeProperty.street}
							</h2>
							<p class="text-muted">
								{activeProperty.city}, {activeProperty.state} {activeProperty.zip} · {activeProperty.propertyType}
							</p>
							<div class="mt-2 flex flex-wrap items-center gap-x-3 text-ink">
								<strong>{activeProperty.customerName}</strong>
								<a href="tel:{activeProperty.customerPhone.replace(/[^\d+]/g, '')}" class="inline-flex min-h-9 items-center gap-1 text-brand underline">
									<Phone class="h-3.5 w-3.5" />
									{activeProperty.customerPhone}
								</a>
							</div>
						</div>

						<button
							type="button"
							onclick={() => demo.openNewJobModal(activeProperty.id)}
							class="cb-btn cb-btn-primary py-2.5"
						>
							<CalendarPlus class="h-4 w-4" />
							<span>Schedule a job</span>
						</button>
					</div>

					<form onsubmit={savePropertyNotes} class="border-b border-border pb-4">
						<div class="grid grid-cols-1 gap-3 sm:grid-cols-3">
							<label class="block sm:col-span-1">
								<span class="cb-label">Gate or lockbox code</span>
								<input
									value={draft.gateCode}
									oninput={(e) => editAccess('gateCode', e.currentTarget.value)}
									type="text"
									class="cb-input mt-1"
								/>
							</label>
							<label class="block sm:col-span-2">
								<span class="cb-label">Access instructions</span>
								<textarea
									value={draft.accessNotes}
									oninput={(e) => editAccess('accessNotes', e.currentTarget.value)}
									rows="2"
									class="cb-textarea mt-1"
								></textarea>
							</label>
						</div>
						<div class="mt-3 flex justify-end">
							<button type="submit" class="cb-btn cb-btn-secondary">
								<Save class="h-3.5 w-3.5" />
								<span>Save changes</span>
							</button>
						</div>
					</form>

					<div>
						<h3 class="text-lg font-bold text-ink">Service history ({activeHistory.length})</h3>

						{#if activeHistory.length === 0}
							<p class="mt-3 rounded-xl border border-dashed border-border p-5 text-center text-sm text-muted">
								No jobs at this address yet.
							</p>
						{:else}
							<div class="mt-3 space-y-2.5">
								{#each activeHistory as job (job.id)}
									{const crew = $derived(demo.getCrew(job.crewId))}
									<button
										type="button"
										onclick={() => demo.openJobDrawer(job.id)}
										class="w-full cursor-pointer rounded-xl border border-border bg-surface p-4 text-left hover:border-brand hover:bg-brand-soft/30"
									>
										<div class="flex flex-wrap items-center justify-between gap-2">
											<div class="flex flex-wrap items-center gap-2">
												<span class="font-bold text-brand underline">{job.jobNumber}</span>
												<span class="text-sm text-muted">
													{formatJobDate(job.date)} · {formatWindow(job.startHour, job.durationHours)}
												</span>
											</div>
											<div class="flex flex-wrap items-center gap-2">
												<span class="text-sm font-bold text-ink">
													{formatCurrency(job.amount)}
												</span>
												<StatusPill status={job.status} compact />
											</div>
										</div>
										<div class="mt-1.5 font-bold text-ink">{job.title}</div>
										<div class="mt-1 text-sm text-muted">
											{demo.termSingular}:
											<strong class="text-ink">{crew?.name ?? 'Unassigned'}</strong>
											{#if job.crewNotes}
												· {job.crewNotes}
											{/if}
										</div>
										{#if job.fieldNotes.length > 0}
											<div class="mt-2 rounded-lg bg-bg px-2.5 py-1.5 text-sm text-ink">
												<strong>Latest field note:</strong>
												{job.fieldNotes[job.fieldNotes.length - 1]}
											</div>
										{/if}
									</button>
								{/each}
							</div>
						{/if}
					</div>
				</div>
			{/if}
		</div>
	</div>
</div>
