<script lang="ts">
	import OnboardTenantModal from '#lib/components/settings/OnboardTenantModal.svelte';
	import Badge from '#lib/components/ui/Badge.svelte';
	import ConfirmDialog from '#lib/components/ui/ConfirmDialog.svelte';
	import PageHeader from '#lib/components/ui/PageHeader.svelte';
	import { BRAND } from '#lib/config/brand.ts';
	import {
		BRAND_ACCENT_LIST,
		BRAND_ACCENTS,
		countEnabledCapabilities,
		FEATURE_CATALOG,
		normalizeSubdomain,
		PLAN_LABELS,
		tenantHostUrl
	} from '#lib/config/tenants.ts';
	import { TRADE_PRESETS } from '#lib/data/seed.ts';
	import { demo } from '#lib/stores/demo.svelte.ts';
	import type {
		ShopSettings,
		TenantPlan,
		TerminologyTerm,
		TradePresetId
	} from '#lib/types/fsm.ts';
	import { copyToClipboard } from '#lib/utils/browser.ts';
	import {
		Check,
		Code2,
		Copy,
		Globe,
		Plus,
		RotateCcw,
		Save,
		SlidersHorizontal
	} from '@lucide/svelte';

	let draft = $state<ShopSettings>($state.snapshot(demo.settings));
	let onboardOpen = $state(false);
	let showJson = $state(false);
	let copiedJson = $state(false);

	$effect(() => {
		draft = $state.snapshot(demo.settings);
	});

	const presetList = Object.values(TRADE_PRESETS);
	const terminologyOptions: TerminologyTerm[] = ['Crew', 'Tech', 'Truck'];
	const planOptions: TenantPlan[] = ['starter', 'growth', 'enterprise'];

	let configJson = $derived(JSON.stringify(draft, null, 2));

	function choosePreset(presetId: TradePresetId) {
		draft.tradePreset = presetId;
		draft.terminology = TRADE_PRESETS[presetId].defaultTerminology;
	}

	let reset: ConfirmDialog;

	function handleSave(e: SubmitEvent) {
		e.preventDefault();
		draft.shopName = draft.shopName.trim();
		draft.subdomain = normalizeSubdomain(draft.subdomain) || 'yourshop';
		draft.customDomain = draft.customDomain?.trim().toLowerCase() || undefined;
		demo.saveSettings(draft);
	}

	async function copyConfigJson() {
		const ok = await copyToClipboard(configJson);
		if (ok) {
			copiedJson = true;
			setTimeout(() => (copiedJson = false), 2000);
		}
	}
</script>

<div class="mx-auto max-w-5xl space-y-4 [overflow-wrap:anywhere]">
	<PageHeader
		title="Tenant config & settings"
		description="Flip modules, feature flags, branding, and subdomain routing per customer from one config."
	>
		{#snippet actions()}
			<button
				type="button"
				onclick={() => (onboardOpen = true)}
				class="cb-btn cb-btn-secondary"
			>
				<Plus class="size-4 text-brand" aria-hidden="true" />
				<span>Onboard tenant</span>
			</button>
			<button
				type="button"
				onclick={() => reset.show()}
				class="cb-btn cb-btn-secondary text-muted hover:text-ink"
			>
				<RotateCcw class="size-4" aria-hidden="true" />
				<span>Reset demo data</span>
			</button>
			<button type="submit" form="tenant-settings-form" class="cb-btn cb-btn-primary px-5">
				<Save class="size-4" aria-hidden="true" />
				<span>Save changes</span>
			</button>
		{/snippet}
	</PageHeader>

	<!-- Platform Tenant Switcher & Onboarding Directory -->
	<section class="cb-card p-4 sm:p-6">
		<div class="flex flex-wrap items-center justify-between gap-2">
			<div>
				<p class="cb-eyebrow">Platform multi-tenancy preview</p>
				<h2 class="mt-0.5 text-lg font-bold text-ink">
					Onboarded tenants ({demo.tenants.length})
				</h2>
				<p class="mt-0.5 text-sm text-muted">
					Click any tenant to load its subdomain config live — nav tabs, schedule views, brand color, and route guards update immediately.
				</p>
			</div>
			<button
				type="button"
				onclick={() => (showJson = !showJson)}
				class="cb-btn cb-btn-secondary cb-btn-sm"
			>
				<Code2 class="size-4" aria-hidden="true" />
				<span>{showJson ? 'Hide' : 'View'} config JSON</span>
			</button>
		</div>

		<div class="mt-4 grid grid-cols-1 gap-3 md:grid-cols-3">
			{#each demo.tenants as tenant (tenant.tenantId)}
				{const active = $derived(tenant.tenantId === demo.activeTenantId)}
				{const caps = $derived(countEnabledCapabilities(tenant))}
				{const accent = $derived(BRAND_ACCENTS[tenant.brandAccent] ?? BRAND_ACCENTS.burgundy)}
				<button
					type="button"
					aria-pressed={active}
					onclick={() => demo.switchTenant(tenant.tenantId)}
					class="flex cursor-pointer flex-col justify-between rounded-xl border p-4 text-left transition-colors {active
						? 'border-brand bg-brand-soft/65 ring-1 ring-brand/25'
						: 'border-border bg-surface hover:border-brand-border hover:bg-bg'}"
				>
					<div class="w-full">
						<div class="flex items-start justify-between gap-2">
							<div class="flex items-center gap-2">
								<span
									class="size-3 shrink-0 rounded-full"
									style:background-color={accent.brand}
								></span>
								<span class="font-bold text-ink">{tenant.shopName}</span>
							</div>
							<Badge tone={active ? 'brand' : 'neutral'}>
								{PLAN_LABELS[tenant.plan]}
							</Badge>
						</div>
						<p class="mt-1.5 flex items-center gap-1.5 text-xs font-medium text-muted">
							<Globe class="size-3.5 shrink-0" aria-hidden="true" />
							<span class="truncate">{tenantHostUrl(tenant)}</span>
						</p>
					</div>

					<div class="mt-3 flex items-center justify-between border-t border-border/70 pt-2.5 text-xs">
						<span class="text-muted">
							{tenant.terminology}s · <strong class="text-ink tabular-nums">{caps.enabled}/{caps.total}</strong> features on
						</span>
						<span class="font-semibold {active ? 'text-brand' : 'text-muted'}">
							{active ? 'Active' : 'Switch'}
						</span>
					</div>
				</button>
			{/each}
		</div>

		{#if showJson}
			<div class="mt-4 rounded-xl border border-border bg-bg p-3.5">
				<div class="flex flex-wrap items-center justify-between gap-2 pb-2">
					<span class="text-xs font-semibold text-muted">
						PostgreSQL <code class="text-ink">tenant_configs.config</code> JSONB payload for
						<strong class="text-ink">{tenantHostUrl(draft)}</strong>
					</span>
					<button type="button" onclick={copyConfigJson} class="cb-btn cb-btn-secondary cb-btn-sm">
						{#if copiedJson}
							<Check class="size-3.5 text-emerald-700" aria-hidden="true" />
							<span>Copied</span>
						{:else}
							<Copy class="size-3.5" aria-hidden="true" />
							<span>Copy JSON</span>
						{/if}
					</button>
				</div>
				<pre class="max-h-72 overflow-auto rounded-lg border border-border bg-surface p-3 text-xs leading-relaxed text-ink"><code>{configJson}</code></pre>
			</div>
		{/if}
	</section>

	<form id="tenant-settings-form" onsubmit={handleSave} class="space-y-4">
		<!-- Domain, Plan & Brand Accent -->
		<section class="cb-card p-4 sm:p-6">
			<h2 class="text-lg font-bold text-ink">Domain, plan &amp; branding</h2>
			<p class="mt-1 text-sm text-muted">
				Every tenant runs on the same deployment and resolves its config automatically from the subdomain.
			</p>

			<div class="mt-4 grid grid-cols-1 gap-4 sm:grid-cols-2">
				<label class="block">
					<span class="cb-label">Shop name</span>
					<input
						bind:value={draft.shopName}
						required
						pattern=".*\S.*"
						title="Enter a shop name"
						type="text"
						class="cb-input mt-1.5"
					/>
				</label>

				<label class="block">
					<span class="cb-label">Tenant subdomain</span>
					<div class="mt-1.5 flex items-center rounded-xl border border-line bg-surface pr-3 focus-within:border-brand focus-within:ring-2 focus-within:ring-brand/15">
						<input
							bind:value={draft.subdomain}
							required
							maxlength="32"
							pattern="[A-Za-z0-9](?:[A-Za-z0-9\x2D]*[A-Za-z0-9])?"
							title="Use letters, numbers or hyphens. Start and end with a letter or number."
							autocapitalize="none"
							spellcheck="false"
							type="text"
							class="min-h-11 w-full bg-transparent px-3.5 py-2 text-base text-ink lowercase focus:outline-none"
						/>
						<span class="shrink-0 text-sm font-medium text-muted">.{BRAND.domain}</span>
					</div>
				</label>

				<label class="block">
					<span class="cb-label">Optional custom domain (Enterprise)</span>
					<input
						bind:value={draft.customDomain}
						type="text"
						placeholder="dispatch.sonoranridge.com"
						autocapitalize="none"
						spellcheck="false"
						class="cb-input mt-1.5 lowercase"
					/>
				</label>

				<label class="block">
					<span class="cb-label">Service area</span>
					<input bind:value={draft.cityRegion} type="text" class="cb-input mt-1.5" />
				</label>
			</div>

			<div class="mt-5 grid grid-cols-1 gap-5 border-t border-border pt-5 sm:grid-cols-2">
				<div>
					<span class="cb-label">Plan tier</span>
					<div class="mt-2 grid grid-cols-3 gap-2">
						{#each planOptions as plan (plan)}
							<button
								type="button"
								aria-pressed={draft.plan === plan}
								onclick={() => (draft.plan = plan)}
								class="cursor-pointer rounded-xl border px-3 py-2.5 text-center text-sm font-semibold transition-colors {draft.plan === plan
									? 'border-brand bg-brand-soft text-brand'
									: 'border-border bg-surface text-ink hover:bg-bg'}"
							>
								{PLAN_LABELS[plan]}
							</button>
						{/each}
					</div>
				</div>

				<div>
					<span class="cb-label">Workspace brand color</span>
					<div class="mt-2 flex flex-wrap gap-2">
						{#each BRAND_ACCENT_LIST as accent (accent.id)}
							{const selected = $derived(draft.brandAccent === accent.id)}
							<button
								type="button"
								aria-pressed={selected}
								onclick={() => (draft.brandAccent = accent.id)}
								class="inline-flex min-h-10 cursor-pointer items-center gap-2 rounded-xl border px-3 py-1.5 text-sm font-semibold transition-colors {selected
									? 'border-ink bg-bg text-ink ring-1 ring-ink/15'
									: 'border-border bg-surface text-muted hover:text-ink'}"
							>
								<span
									class="flex size-4 items-center justify-center rounded-full text-white"
									style:background-color={accent.brand}
								>
									{#if selected}
										<Check class="size-3" />
									{/if}
								</span>
								<span>{accent.label}</span>
							</button>
						{/each}
					</div>
				</div>
			</div>

			<p class="mt-4 text-sm text-muted">
				Workspace URL:
				<strong class="text-ink">https://{tenantHostUrl(draft)}</strong>
				· Customer request form:
				<a href="/request" target="_blank" rel="noopener" class="font-semibold text-brand underline">
					https://{tenantHostUrl(draft)}/request
				</a>
			</p>
		</section>

		<!-- Feature Flags & Modules -->
		<section class="cb-card p-4 sm:p-6">
			<div class="flex items-center gap-2">
				<SlidersHorizontal class="size-5 text-brand" aria-hidden="true" />
				<h2 class="text-lg font-bold text-ink">Feature flags &amp; modules</h2>
			</div>
			<p class="mt-1 text-sm text-muted">
				Turn off anything a shop doesn't need during onboarding. Disabled modules and views disappear from navigation, toolbars, and direct URLs.
			</p>

			<div class="mt-5">
				<h3 class="cb-section-label">Navigation modules</h3>
				<div class="mt-2.5 grid grid-cols-1 gap-2.5 sm:grid-cols-3">
					<label class="cb-checkbox-row justify-between">
						<div>
							<span class="block font-semibold text-ink">Requests inbox</span>
							<span class="text-xs text-muted">Public intake form &amp; triage</span>
						</div>
						<input
							type="checkbox"
							bind:checked={draft.modules.requests}
							class="size-5 shrink-0 accent-brand"
						/>
					</label>

					<label class="cb-checkbox-row justify-between">
						<div>
							<span class="block font-semibold text-ink">Equipment log</span>
							<span class="text-xs text-muted">Check-out pills &amp; asset tracking</span>
						</div>
						<input
							type="checkbox"
							bind:checked={draft.modules.equipment}
							class="size-5 shrink-0 accent-brand"
						/>
					</label>

					<label class="cb-checkbox-row justify-between">
						<div>
							<span class="block font-semibold text-ink">Billing &amp; revenue</span>
							<span class="text-xs text-muted">Revenue hero &amp; invoice prep</span>
						</div>
						<input
							type="checkbox"
							bind:checked={draft.modules.billing}
							class="size-5 shrink-0 accent-brand"
						/>
					</label>
				</div>
			</div>

			<div class="mt-6 border-t border-border pt-5">
				<h3 class="cb-section-label">Dispatch &amp; field feature flags</h3>
				<div class="mt-2.5 grid grid-cols-1 gap-2.5 sm:grid-cols-2 lg:grid-cols-3">
					{#each FEATURE_CATALOG as item (item.key)}
						<label class="cb-checkbox-row items-start justify-between gap-3">
							<div class="min-w-0">
								<span class="block font-semibold text-ink">{item.label}</span>
								<span class="mt-0.5 block text-xs leading-snug text-muted">{item.description}</span>
							</div>
							<input
								type="checkbox"
								bind:checked={draft.features[item.key]}
								class="mt-0.5 size-5 shrink-0 accent-brand"
							/>
						</label>
					{/each}
				</div>
			</div>
		</section>

		<!-- Trade Preset & Terminology -->
		<div class="grid grid-cols-1 gap-4 md:grid-cols-[minmax(0,1.4fr)_minmax(0,1fr)]">
			<section class="cb-card p-4 sm:p-6">
				<h2 class="text-lg font-bold text-ink">Trade template</h2>
				<p class="mt-1 text-sm text-muted">
					Sets default job types, checklists, and starter terminology.
				</p>

				<div class="mt-4 grid grid-cols-1 gap-2.5 sm:grid-cols-3">
					{#each presetList as preset (preset.id)}
						{const selected = $derived(draft.tradePreset === preset.id)}
						<button
							type="button"
							aria-pressed={selected}
							onclick={() => choosePreset(preset.id)}
							class="flex cursor-pointer flex-col justify-between rounded-xl border p-3.5 text-left transition-colors {selected
								? 'border-brand bg-brand-soft/70 ring-1 ring-brand/20'
								: 'border-border bg-surface hover:bg-bg'}"
						>
							<div class="w-full">
								<div class="flex items-center justify-between gap-2">
									<span class="text-sm font-bold text-ink">{preset.label}</span>
									{#if selected}
										<span class="flex size-5 shrink-0 items-center justify-center rounded-full bg-brand text-white">
											<Check class="size-3.5" />
										</span>
									{/if}
								</div>
								<p class="mt-1 text-xs leading-relaxed text-muted">{preset.description}</p>
							</div>
						</button>
					{/each}
				</div>
			</section>

			<section class="cb-card p-4 sm:p-6">
				<h2 class="text-lg font-bold text-ink">Schedule label</h2>
				<p class="mt-1 text-sm text-muted">What does this shop call each team or vehicle?</p>

				<div class="mt-4 grid grid-cols-3 gap-2">
					{#each terminologyOptions as term (term)}
						<button
							type="button"
							aria-pressed={draft.terminology === term}
							onclick={() => (draft.terminology = term)}
							class="cursor-pointer rounded-xl border px-1 py-3 text-center font-semibold transition-colors {draft.terminology === term
								? 'border-brand bg-brand-soft text-brand'
								: 'border-border bg-surface text-ink hover:bg-bg'}"
						>
							{term}
						</button>
					{/each}
				</div>
			</section>
		</div>

		<!-- Printed Sheet Field Config -->
		{#if draft.features.printSheets}
			<section class="cb-card p-4 sm:p-6">
				<div class="flex flex-wrap items-center justify-between gap-2">
					<div>
						<h2 class="text-lg font-bold text-ink">
							Include on printed {draft.terminology.toLowerCase()} sheets
						</h2>
					</div>
					<a href="/demo/print" target="_blank" rel="noopener" class="cb-btn cb-btn-secondary">
						Preview saved sheet
					</a>
				</div>

				<div class="mt-4 grid grid-cols-1 gap-2.5 sm:grid-cols-2 lg:grid-cols-3">
					<label class="cb-checkbox-row">
						<input
							type="checkbox"
							bind:checked={draft.printFields.showCustomerPhone}
							class="size-5 shrink-0 accent-brand"
						/>
						<span>Customer phone number</span>
					</label>

					<label class="cb-checkbox-row">
						<input
							type="checkbox"
							bind:checked={draft.printFields.showGateNotes}
							class="size-5 shrink-0 accent-brand"
						/>
						<span>Gate and access notes</span>
					</label>

					<label class="cb-checkbox-row">
						<input
							type="checkbox"
							bind:checked={draft.printFields.showChecklist}
							class="size-5 shrink-0 accent-brand"
						/>
						<span>Work checklist</span>
					</label>

					<label class="cb-checkbox-row">
						<input
							type="checkbox"
							bind:checked={draft.printFields.showEquipment}
							class="size-5 shrink-0 accent-brand"
						/>
						<span>Assigned equipment</span>
					</label>

					<label class="cb-checkbox-row">
						<input
							type="checkbox"
							bind:checked={draft.printFields.showSignatureBox}
							class="size-5 shrink-0 accent-brand"
						/>
						<span>Field notes and signature</span>
					</label>
				</div>
			</section>
		{/if}

		<div class="flex justify-end pt-2">
			<button type="submit" class="cb-btn cb-btn-primary px-6 py-2.5">
				<Save class="size-4" aria-hidden="true" />
				<span>Save changes</span>
			</button>
		</div>
	</form>
</div>

<OnboardTenantModal open={onboardOpen} onclose={() => (onboardOpen = false)} />

<ConfirmDialog
	bind:this={reset}
	title="Reset all demo data?"
	description="This removes your changes to tenants, jobs, customers, requests, equipment and settings."
	confirm="Reset demo data"
	onconfirm={() => demo.resetDemoData()}
/>
