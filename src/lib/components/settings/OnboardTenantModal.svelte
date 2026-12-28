<script lang="ts">
	import Modal from '#lib/components/ui/Modal.svelte';
	import { BRAND } from '#lib/config/brand.ts';
	import {
		BRAND_ACCENT_LIST,
		DEFAULT_FEATURES,
		FEATURE_CATALOG,
		normalizeSubdomain,
		PLAN_LABELS
	} from '#lib/config/tenants.ts';
	import { TRADE_PRESETS } from '#lib/data/seed.ts';
	import { demo } from '#lib/stores/demo.svelte.ts';
	import type {
		BrandAccentId,
		EnabledModules,
		TenantFeatures,
		TenantPlan,
		TradePresetId
	} from '#lib/types/fsm.ts';
	import { Check, Plus } from '@lucide/svelte';

	let {
		open,
		onclose
	}: {
		open: boolean;
		onclose: () => void;
	} = $props();

	let shopName = $state('');
	let subdomain = $state('');
	let subdomainTouched = $state(false);
	let cityRegion = $state('Phoenix Metro, AZ');
	let plan = $state<TenantPlan>('growth');
	let brandAccent = $state<BrandAccentId>('burgundy');
	let tradePreset = $state<TradePresetId>('hvac_plumbing');
	let modules = $state<EnabledModules>({
		requests: true,
		equipment: true,
		billing: true
	});
	let features = $state<TenantFeatures>({ ...DEFAULT_FEATURES });

	const presetList = Object.values(TRADE_PRESETS);
	const planList: TenantPlan[] = ['starter', 'growth', 'enterprise'];

	$effect(() => {
		if (open) {
			shopName = '';
			subdomain = '';
			subdomainTouched = false;
			cityRegion = 'Phoenix Metro, AZ';
			plan = 'growth';
			brandAccent = 'burgundy';
			tradePreset = 'hvac_plumbing';
			modules = { requests: true, equipment: true, billing: true };
			features = { ...DEFAULT_FEATURES };
		}
	});

	function onShopNameInput(value: string) {
		shopName = value;
		if (!subdomainTouched) {
			subdomain = normalizeSubdomain(value);
		}
	}

	function applyPlanTemplate(nextPlan: TenantPlan) {
		plan = nextPlan;
		if (nextPlan === 'starter') {
			modules = { requests: true, equipment: false, billing: false };
			features = {
				...DEFAULT_FEATURES,
				monthView: false,
				timeOff: false,
				autoAssign: false,
				mobileCrewApp: false,
				customerLiveStatus: false,
				csvExport: false
			};
		} else if (nextPlan === 'growth') {
			modules = { requests: true, equipment: false, billing: true };
			features = { ...DEFAULT_FEATURES, printSheets: false };
		} else {
			modules = { requests: true, equipment: true, billing: true };
			features = { ...DEFAULT_FEATURES };
		}
	}

	function handleSubmit(e: SubmitEvent) {
		e.preventDefault();
		const trimmed = shopName.trim();
		if (!trimmed) return;
		const preset = TRADE_PRESETS[tradePreset];
		demo.onboardTenant({
			shopName: trimmed,
			subdomain: normalizeSubdomain(subdomain || trimmed) || 'newshop',
			cityRegion: cityRegion.trim() || 'Phoenix Metro, AZ',
			plan,
			brandAccent,
			tradePreset,
			terminology: preset.defaultTerminology,
			modules: { ...modules },
			features: { ...features },
			printFields: {
				showCustomerPhone: true,
				showGateNotes: true,
				showChecklist: true,
				showEquipment: modules.equipment,
				showSignatureBox: true
			}
		});
		onclose();
	}
</script>

<Modal
	{open}
	title="Onboard new tenant"
	subtitle="Provision a config-driven workspace with its own subdomain, branding, and feature flags."
	maxWidthClass="max-w-2xl"
	{onclose}
>
	<form id="onboard-tenant-form" onsubmit={handleSubmit} class="space-y-5">
		<div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
			<label class="block">
				<span class="cb-label">Shop name</span>
				<input
					type="text"
					required
					value={shopName}
					oninput={(e) => onShopNameInput((e.currentTarget as HTMLInputElement).value)}
					placeholder="e.g. Mesa Valley Plumbing"
					class="cb-input mt-1.5"
				/>
			</label>

			<label class="block">
				<span class="cb-label">Subdomain</span>
				<div class="mt-1.5 flex items-center rounded-xl border border-line bg-surface pr-3 focus-within:border-brand focus-within:ring-2 focus-within:ring-brand/15">
					<input
						type="text"
						required
						value={subdomain}
						oninput={(e) => {
							subdomainTouched = true;
							subdomain = normalizeSubdomain((e.currentTarget as HTMLInputElement).value);
						}}
						placeholder="mesavalley"
						class="min-h-11 w-full bg-transparent px-3.5 py-2 text-base text-ink focus:outline-none"
					/>
					<span class="shrink-0 text-sm font-medium text-muted">.{BRAND.domain}</span>
				</div>
			</label>
		</div>

		<div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
			<label class="block">
				<span class="cb-label">Service area</span>
				<input
					type="text"
					bind:value={cityRegion}
					placeholder="Mesa & Gilbert, AZ"
					class="cb-input mt-1.5"
				/>
			</label>

			<div>
				<span class="cb-label">Brand accent</span>
				<div class="mt-1.5 flex flex-wrap gap-2">
					{#each BRAND_ACCENT_LIST as accent (accent.id)}
						{const active = $derived(brandAccent === accent.id)}
						<button
							type="button"
							aria-pressed={active}
							onclick={() => (brandAccent = accent.id)}
							class="inline-flex min-h-10 cursor-pointer items-center gap-2 rounded-xl border px-3 py-1.5 text-sm font-semibold transition-colors {active
								? 'border-ink bg-bg text-ink ring-1 ring-ink/15'
								: 'border-border bg-surface text-muted hover:text-ink'}"
						>
							<span
								class="flex size-4 items-center justify-center rounded-full text-white"
								style:background-color={accent.brand}
							>
								{#if active}
									<Check class="size-3" />
								{/if}
							</span>
							<span>{accent.label}</span>
						</button>
					{/each}
				</div>
			</div>
		</div>

		<div>
			<span class="cb-label">Plan & default feature bundle</span>
			<div class="mt-1.5 grid grid-cols-3 gap-2">
				{#each planList as item (item)}
					<button
						type="button"
						aria-pressed={plan === item}
						onclick={() => applyPlanTemplate(item)}
						class="cursor-pointer rounded-xl border px-3 py-2.5 text-center text-sm font-semibold transition-colors {plan === item
							? 'border-brand bg-brand-soft text-brand'
							: 'border-border bg-surface text-ink hover:bg-bg'}"
					>
						{PLAN_LABELS[item]}
					</button>
				{/each}
			</div>
		</div>

		<div>
			<span class="cb-label">Trade template</span>
			<div class="mt-1.5 grid grid-cols-1 gap-2 sm:grid-cols-3">
				{#each presetList as preset (preset.id)}
					<button
						type="button"
						aria-pressed={tradePreset === preset.id}
						onclick={() => (tradePreset = preset.id)}
						class="cursor-pointer rounded-xl border px-3 py-2.5 text-left text-sm font-semibold transition-colors {tradePreset === preset.id
							? 'border-brand bg-brand-soft text-brand'
							: 'border-border bg-surface text-ink hover:bg-bg'}"
					>
						<span class="block">{preset.label}</span>
						<span class="mt-0.5 block text-xs font-normal text-muted">
							Default label: {preset.defaultTerminology}
						</span>
					</button>
				{/each}
			</div>
		</div>

		<div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
			<div>
				<span class="cb-label">Enabled modules</span>
				<div class="mt-1.5 space-y-2">
					<label class="cb-checkbox-row justify-between py-2">
						<span class="text-sm font-medium">Requests inbox</span>
						<input type="checkbox" bind:checked={modules.requests} class="size-4 accent-brand" />
					</label>
					<label class="cb-checkbox-row justify-between py-2">
						<span class="text-sm font-medium">Equipment tracking</span>
						<input type="checkbox" bind:checked={modules.equipment} class="size-4 accent-brand" />
					</label>
					<label class="cb-checkbox-row justify-between py-2">
						<span class="text-sm font-medium">Billing & revenue</span>
						<input type="checkbox" bind:checked={modules.billing} class="size-4 accent-brand" />
					</label>
				</div>
			</div>

			<div>
				<span class="cb-label">Key feature flags</span>
				<div class="mt-1.5 grid grid-cols-1 gap-1.5">
					{#each FEATURE_CATALOG.slice(0, 6) as item (item.key)}
						<label class="cb-checkbox-row justify-between py-1.5">
							<span class="text-sm font-medium">{item.label}</span>
							<input type="checkbox" bind:checked={features[item.key]} class="size-4 accent-brand" />
						</label>
					{/each}
				</div>
			</div>
		</div>
	</form>

	{#snippet footer(close)}
		<button type="button" onclick={close} class="cb-btn cb-btn-secondary">Cancel</button>
		<button type="submit" form="onboard-tenant-form" class="cb-btn cb-btn-primary">
			<Plus class="size-4" aria-hidden="true" />
			<span>Provision workspace</span>
		</button>
	{/snippet}
</Modal>
