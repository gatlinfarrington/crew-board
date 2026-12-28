<script lang="ts">
	import { page } from '$app/state';
	import FakeDataBadge from '#lib/components/FakeDataBadge.svelte';
	import FloatingNav from '#lib/components/FloatingNav.svelte';
	import NewJobModal from '#lib/components/NewJobModal.svelte';
	import SavedBanner from '#lib/components/SavedBanner.svelte';
	import WorkOrderDrawer from '#lib/components/WorkOrderDrawer.svelte';
	import { tenantHostUrl, tenantThemeStyle } from '#lib/config/tenants.ts';
	import { demo } from '#lib/stores/demo.svelte.ts';
	import { Globe, Lock, Settings } from '@lucide/svelte';
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();
	let pathname = $derived(page.url.pathname);
	let isCrewView = $derived(pathname.startsWith('/demo/crew'));
	let themeStyle = $derived(tenantThemeStyle(demo.settings.brandAccent));

	// Enforce tenant module & feature flags on direct route access (mirrors Phase 2 API middleware)
	let disabledFeatureInfo = $derived.by(() => {
		if (pathname.startsWith('/demo/requests') && !demo.modules.requests) {
			return { name: 'Requests inbox', flag: 'modules.requests' };
		}
		if (pathname.startsWith('/demo/equipment') && !demo.modules.equipment) {
			return { name: 'Equipment tracking', flag: 'modules.equipment' };
		}
		if (pathname.startsWith('/demo/billing') && !demo.modules.billing) {
			return { name: 'Billing & revenue prep', flag: 'modules.billing' };
		}
		if (pathname.startsWith('/demo/print') && !demo.features.printSheets) {
			return { name: 'Printable crew sheets', flag: 'features.printSheets' };
		}
		if (pathname.startsWith('/demo/crew') && !demo.features.mobileCrewApp) {
			return { name: `Mobile ${demo.termSingular.toLowerCase()} view`, flag: 'features.mobileCrewApp' };
		}
		return null;
	});
</script>

<div class="min-h-screen bg-bg text-ink" style={themeStyle}>
	{#if !isCrewView || disabledFeatureInfo}
		<FloatingNav />
	{/if}

	<main
		class={isCrewView && !disabledFeatureInfo
			? 'min-h-screen'
			: 'mx-auto max-w-[1448px] px-3 pb-16 sm:px-6 print:p-0'}
	>
		{#if !isCrewView || disabledFeatureInfo}
			<div class="mb-1 min-h-9 print:hidden {demo.bannerMessage ? 'sticky top-18 z-20 sm:top-22' : ''}">
				{#if !demo.bannerMessage}
					<div class="flex min-h-9 flex-wrap items-center justify-between gap-2 px-1">
						<div class="flex min-w-0 flex-wrap items-center gap-2">
							<span class="truncate text-sm font-semibold text-ink">{demo.settings.shopName}</span>
							<span class="hidden text-border sm:inline">·</span>
							<label class="inline-flex items-center gap-1.5 rounded-full border border-border bg-surface px-2.5 py-0.5 text-xs font-medium text-muted shadow-2xs">
								<Globe class="size-3.5 shrink-0 text-brand" aria-hidden="true" />
								<span class="sr-only">Active tenant workspace</span>
								<select
									aria-label="Switch active tenant workspace"
									value={demo.activeTenantId}
									onchange={(e) => demo.switchTenant((e.currentTarget as HTMLSelectElement).value)}
									class="max-w-[220px] cursor-pointer truncate bg-transparent pr-1 font-medium text-ink focus:outline-none"
								>
									{#each demo.tenants as tenant (tenant.tenantId)}
										<option value={tenant.tenantId}>
											{tenantHostUrl(tenant)}
										</option>
									{/each}
								</select>
							</label>
						</div>
						<div class="shrink-0"><FakeDataBadge /></div>
					</div>
				{/if}
				<SavedBanner />
			</div>
		{:else if demo.bannerMessage}
			<div class="fixed inset-x-3 bottom-4 z-40 mx-auto max-w-md print:hidden">
				<SavedBanner />
			</div>
		{/if}

		{#if disabledFeatureInfo}
			<section class="cb-card mx-auto mt-8 max-w-lg p-6 text-center sm:p-8">
				<div class="mx-auto flex size-12 items-center justify-center rounded-2xl bg-brand-soft text-brand">
					<Lock class="size-5" aria-hidden="true" />
				</div>
				<h1 class="mt-4 text-xl font-bold text-ink">
					{disabledFeatureInfo.name} is turned off for {demo.settings.shopName}
				</h1>
				<p class="mt-2 text-sm text-muted">
					This workspace (<strong class="text-ink">{demo.tenantHost}</strong>) has
					<code class="rounded bg-bg px-1.5 py-0.5 text-xs font-semibold text-brand">{disabledFeatureInfo.flag}</code>
					disabled in its tenant config.
				</p>
				<div class="mt-6 flex flex-wrap justify-center gap-2.5">
					<a href="/demo/board" class="cb-btn cb-btn-primary">Back to Schedule</a>
					<a href="/demo/settings" class="cb-btn cb-btn-secondary">
						<Settings class="size-4" aria-hidden="true" />
						<span>Manage tenant flags</span>
					</a>
				</div>
			</section>
		{:else}
			{@render children()}
		{/if}
	</main>
	<WorkOrderDrawer />
	<NewJobModal />
</div>
