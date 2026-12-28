<script lang="ts">
	import { page } from '$app/state';
	import FakeDataBadge from '#lib/components/FakeDataBadge.svelte';
	import FieldSelect from '#lib/components/ui/FieldSelect.svelte';
	import { ApiError, api, setActiveTenantSlug, unwrapApi } from '#lib/api/client.ts';
	import { BRAND } from '#lib/config/brand.ts';
	import { demo } from '#lib/stores/demo.svelte.ts';
	import type { CustomerRequest } from '#lib/types/fsm.ts';
	import { ArrowLeft, CheckCircle2, Send } from '@lucide/svelte';

	let isLiveMode = $derived(page.url.searchParams.get('live') === '1');
	let liveTenantSlug = $derived(page.url.searchParams.get('tenant') || demo.settings.subdomain);

	let customerName = $state('');
	let customerPhone = $state('');
	let customerEmail = $state('');
	let street = $state('');
	let city = $state('Phoenix');
	let zip = $state('85016');
	let serviceType = $state('Water Mitigation & Drywall');
	let preferredWindow = $state('');
	let description = $state('');
	let accessNotes = $state('');
	let submittedRequest = $state<CustomerRequest | null>(null);
	let liveStatusToken = $state<string | null>(null);
	let submitting = $state(false);
	let submitError = $state<string | null>(null);

	async function handleSubmit(e: SubmitEvent) {
		e.preventDefault();
		submitError = null;
		if (isLiveMode) {
			submitting = true;
			setActiveTenantSlug(liveTenantSlug);
			try {
				const res = await api.POST('/api/v1/public/requests', {
					body: {
						customerName,
						customerPhone,
						customerEmail,
						street,
						city,
						zip,
						serviceType,
						preferredWindow,
						description,
						accessNotes
					}
				});
				const receipt = unwrapApi(res);
				liveStatusToken = receipt.statusToken;
				submittedRequest = {
					id: receipt.id,
					customerName,
					customerPhone,
					customerEmail,
					street,
					city,
					zip,
					serviceType,
					preferredWindow,
					description,
					accessNotes,
					status: 'new',
					receivedAt: receipt.receivedAt,
					linkedJobId: null,
					statusToken: receipt.statusToken
				};
				requestAnimationFrame(() => document.getElementById('confirmation')?.focus());
			} catch (err) {
				submitError =
					err instanceof ApiError
						? err.detail
						: 'Unable to submit your request right now. Please call the office.';
			} finally {
				submitting = false;
			}
			return;
		}

		submittedRequest = demo.createRequest({
			customerName,
			customerPhone,
			customerEmail,
			street,
			city,
			zip,
			serviceType,
			preferredWindow,
			description,
			accessNotes
		});
		requestAnimationFrame(() => document.getElementById('confirmation')?.focus());
	}

	function resetForm() {
		submittedRequest = null;
		liveStatusToken = null;
		submitError = null;
		customerName = '';
		customerPhone = '';
		customerEmail = '';
		street = '';
		city = 'Phoenix';
		zip = '85016';
		serviceType = 'Water Mitigation & Drywall';
		preferredWindow = '';
		description = '';
		accessNotes = '';
		requestAnimationFrame(() => document.getElementById('full-name')?.focus());
	}
</script>

<main class="min-h-screen bg-bg px-3 pt-2 pb-10 text-ink [overflow-wrap:anywhere] sm:px-5 sm:pt-4">
	<div class="mx-auto mb-2.5 flex max-w-2xl flex-wrap items-center justify-between gap-x-3 text-sm text-muted">
		<a href="/demo/requests" class="inline-flex min-h-10 items-center gap-1 font-semibold text-brand hover:underline">
			<ArrowLeft class="size-4" /> Back to requests
		</a>
		<span>Preview: {demo.settings.subdomain}.{BRAND.domain}/request</span>
	</div>

	<div class="cb-card mx-auto max-w-2xl p-4 sm:px-7 sm:py-5">
		<div class="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1 border-b border-border pb-3.5">
			<div>
				<p class="text-sm font-semibold text-brand">{demo.settings.shopName} · {demo.settings.cityRegion}</p>
				<h1 class="mt-0.5 text-2xl font-bold">Request service</h1>
			</div>
			{#if !submittedRequest}
				<p class="text-sm text-muted">Demo form — use sample contact details.</p>
			{/if}
		</div>

		{#if submittedRequest}
			<div class="mt-4">
				<h2 id="confirmation" tabindex="-1" class="flex items-center gap-2 text-xl font-bold">
					<CheckCircle2 class="size-6 shrink-0 text-emerald-700" /> Request received
				</h2>
				<p class="mt-2 text-muted">
					Your request for <strong class="text-ink">{submittedRequest.street}, {submittedRequest.city}</strong>
					{isLiveMode ? 'has been delivered to the office inbox.' : 'is in the demo inbox.'} No appointment has been booked yet.
				</p>
				<div class="mt-5 flex flex-wrap gap-2">
					{#if isLiveMode && liveStatusToken}
						<a
							href="/status/{liveStatusToken}?tenant={liveTenantSlug}"
							class="cb-btn cb-btn-primary"
						>
							Track request
						</a>
					{:else}
						<a href="/status/demo?request={submittedRequest.id}" class="cb-btn cb-btn-primary">Track request</a>
					{/if}
					<button type="button" onclick={resetForm} class="cb-btn cb-btn-secondary">Send another request</button>
				</div>
			</div>
		{:else}
			{#if submitError}
				<div
					role="alert"
					class="mt-4 rounded-xl border border-danger/30 bg-danger/5 px-3.5 py-2.5 text-sm font-medium text-danger"
				>
					{submitError}
				</div>
			{/if}
			<form onsubmit={handleSubmit} class="mt-4 space-y-3">
				<div class="grid grid-cols-1 gap-3 sm:grid-cols-3">
					<label class="block">
						<span class="cb-label">Full name</span>
						<input
							id="full-name"
							bind:value={customerName}
							required
							autocomplete="name"
							pattern=".*\S.*"
							title="Enter your name"
							type="text"
							class="cb-input mt-1"
						/>
					</label>

					<label class="block">
						<span class="cb-label">Phone number</span>
						<input
							bind:value={customerPhone}
							required
							type="tel"
							autocomplete="tel"
							pattern=".*[0-9].*"
							title="Enter a phone number with digits"
							placeholder="(480) 555-0192"
							class="cb-input mt-1"
						/>
					</label>

					<label class="block">
						<span class="cb-label">Email (optional)</span>
						<input
							bind:value={customerEmail}
							type="email"
							autocomplete="email"
							class="cb-input mt-1"
						/>
					</label>
				</div>

				<div class="grid grid-cols-1 gap-3 border-t border-border pt-3 sm:grid-cols-6">
					<label class="block sm:col-span-3">
						<span class="cb-label">Street address</span>
						<input
							bind:value={street}
							required
							autocomplete="address-line1"
							pattern=".*\S.*"
							title="Enter a street address"
							type="text"
							class="cb-input mt-1"
						/>
					</label>
					<label class="block sm:col-span-2">
						<span class="cb-label">City</span>
						<input
							bind:value={city}
							required
							pattern=".*\S.*"
							title="Enter a city"
							autocomplete="address-level2"
							type="text"
							class="cb-input mt-1"
						/>
					</label>
					<label class="block">
						<span class="cb-label">ZIP code</span>
						<input
							bind:value={zip}
							required
							type="text"
							inputmode="numeric"
							pattern={'[0-9]{5}(-[0-9]{4})?'}
							title="Use a ZIP code like 85016 or 85016-1234"
							autocomplete="postal-code"
							class="cb-input mt-1"
						/>
					</label>
				</div>

				<div class="grid grid-cols-1 gap-3 border-t border-border pt-3 sm:grid-cols-2">
					<FieldSelect label="Service needed" bind:value={serviceType} options={[
						{ value: 'Water Mitigation & Drywall', label: 'Water damage & drywall' },
						{ value: 'Plumbing & Leak Repair', label: 'Plumbing & leaks' },
						{ value: 'HVAC & Air Systems', label: 'Heating & cooling' },
						{ value: 'Carpet & Tile Restoration', label: 'Carpet & tile' },
						{ value: 'General Contracting & Repairs', label: 'General repairs' }
					]} />

					<label class="block">
						<span class="cb-label">Preferred time (optional)</span>
						<input
							bind:value={preferredWindow}
							type="text"
							placeholder="Next available"
							class="cb-input mt-1"
						/>
					</label>
				</div>

				<div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
					<label class="block">
						<span class="cb-label">How can we help?</span>
						<textarea
							bind:value={description}
							oninput={(e) => e.currentTarget.setCustomValidity(e.currentTarget.value.trim() ? '' : 'Describe the work you need.')}
							required
							rows="2"
							placeholder="Describe the work you need."
							class="cb-textarea mt-1"
						></textarea>
					</label>

					<label class="block">
						<span class="cb-label">Access instructions (optional)</span>
						<textarea
							bind:value={accessNotes}
							rows="2"
							placeholder="Gate, parking, or pet notes"
							class="cb-textarea mt-1"
						></textarea>
					</label>
				</div>

				<div class="flex flex-wrap items-center justify-between gap-3 border-t border-border pt-3.5">
					<span class="text-sm text-muted">Powered by {BRAND.name}</span>
					<button type="submit" disabled={submitting} class="cb-btn cb-btn-primary w-full sm:w-auto">
						<Send class="h-4 w-4" />
						<span>{submitting ? 'Sending…' : 'Send request'}</span>
					</button>
				</div>
			</form>
		{/if}
	</div>

	{#if !isLiveMode}
		<FakeDataBadge />
	{/if}
</main>
