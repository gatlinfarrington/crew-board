<script lang="ts">
	import { page } from '$app/state';
	import { tick } from 'svelte';
	import { prefersReducedMotion } from 'svelte/motion';
	import { fly } from 'svelte/transition';
	import { Menu, Plus, Search, X } from '@lucide/svelte';
	import BrandMark from '#lib/components/ui/BrandMark.svelte';
	import PillNav from '#lib/components/ui/PillNav.svelte';
	import { demo, formatWindow } from '#lib/stores/demo.svelte.ts';
	import { formatJobDate } from '#lib/utils/format.ts';

	let header: HTMLElement;
	let toggle: HTMLButtonElement;
	let input = $state<HTMLInputElement>();
	let open = $state(false);
	let search = $state('');
	let query = $derived(search.trim().toLowerCase());
	let items = $derived([
		{ label: 'Schedule', href: '/demo/board' },
		{ label: 'Customers', href: '/demo/customers' },
		{ label: 'Requests', href: '/demo/requests', count: demo.newRequestCount, enabled: demo.settings.modules.requests },
		{ label: 'Equipment', href: '/demo/equipment', enabled: demo.settings.modules.equipment },
		{ label: 'Billing', href: '/demo/billing', enabled: demo.settings.modules.billing },
		{ label: 'Settings', href: '/demo/settings' }
	].filter(item => item.enabled !== false));

	let matches = $derived.by(() => {
		if (!query) return { jobs: [], customers: [] };
		const digits = /^[\d\s()+.-]+$/.test(query) ? query.replace(/\D/g, '') : '';
		const customers = demo.properties.filter(p =>
			`${p.customerName} ${p.street} ${p.city} ${p.state} ${p.zip}`.toLowerCase().includes(query)
			|| (digits && p.customerPhone.replace(/\D/g, '').includes(digits))
		);
		const ids = new Set(customers.map(p => p.id));
		const jobs = demo.jobs.filter(job => ids.has(job.propertyId)
			|| `${job.title} ${job.jobNumber}`.toLowerCase().includes(query));
		return { jobs, customers };
	});

	function close() {
		open = false;
	}

	async function expand(focusSearch: boolean) {
		if (!open) search = '';
		open = true;
		await tick();
		if (focusSearch) input?.focus();
	}

	function newJob() {
		close();
		demo.openNewJobModal();
	}

	function dismiss(event: Event) {
		if (open && !header.contains(event.target as Node)) close();
	}

	function keydown(event: KeyboardEvent) {
		if (event.defaultPrevented || event.isComposing || event.metaKey || event.ctrlKey || event.altKey ||
			document.querySelector('dialog[open]')) return;
		if (open && event.key === 'Escape') {
			event.preventDefault();
			close();
			toggle.focus();
			return;
		}
		const target = event.target as HTMLElement;
		if (target instanceof HTMLElement && (target.isContentEditable || target.closest('input, textarea, [role="combobox"], [role="listbox"]'))) return;
		if (event.key === '/') {
			event.preventDefault();
			expand(true);
		} else if (event.key.toLowerCase() === 'n') {
			event.preventDefault();
			newJob();
		}
	}
</script>

<svelte:window onkeydown={keydown} onpointerdown={dismiss} onfocusin={dismiss} onpopstate={close} />

<header bind:this={header} class="sticky top-0 z-30 mx-auto bg-bg px-3 pt-3 pb-2 sm:px-6 sm:pt-4 print:hidden">
	<div class="relative mx-auto max-w-[1400px]">
		<div class="cb-nav-shell flex items-center justify-between gap-2 py-2 pr-2 pl-4 sm:py-2.5 sm:pr-2.5 sm:pl-5">
			<BrandMark compact />
			<PillNav {items} current={page.url.pathname} onselect={close} class="hidden items-center min-[1120px]:flex xl:gap-1" />
			<div class="flex items-center gap-1.5 sm:gap-2.5">
				<button type="button" bind:this={toggle} aria-expanded={open} aria-keyshortcuts="/"
					onclick={() => open ? close() : expand(window.innerWidth >= 1120)}
					class="cb-btn cb-btn-pill cb-btn-subtle gap-1.5 px-3 aria-expanded:bg-brand-soft aria-expanded:text-brand sm:px-4">
					{#if open}
						<X size={17} /> Close
					{:else}
						<Menu size={17} class="min-[1120px]:hidden" /><span class="min-[1120px]:hidden">Menu</span>
						<Search size={17} class="hidden min-[1120px]:block" /><span class="hidden min-[1120px]:inline">Search</span>
						<kbd class="hidden rounded border border-line bg-surface px-1.5 text-xs text-muted xl:inline">/</kbd>
					{/if}
				</button>
				<button type="button" aria-keyshortcuts="N" onclick={newJob} class="cb-btn cb-btn-primary cb-btn-pill px-3 sm:px-5">
					<Plus size={18} /> New job
				</button>
			</div>
		</div>

		{#if open}
			<div transition:fly={{ y: -10, duration: prefersReducedMotion.current ? 0 : 180 }}
				class="cb-card absolute top-full right-0 mt-2 flex max-h-[calc(100dvh-7rem)] w-full max-w-md flex-col gap-2 overflow-auto overscroll-contain p-3 shadow-xl">
				<label class="relative block">
					<Search class="pointer-events-none absolute top-1/2 left-3.5 size-4 -translate-y-1/2 text-muted" />
					<input bind:this={input} type="search" bind:value={search} aria-label="Search jobs and customers"
						placeholder="Search jobs and customers" class="cb-input-search" />
				</label>
				{#if query}
					<div class="min-h-0 overflow-y-auto p-1">
						{#if !matches.jobs.length && !matches.customers.length}
							<p class="px-3 py-4 text-muted" role="status">No matches. Try a street, phone number or job number.</p>
						{/if}
						{#if matches.jobs.length}
							<h2 class="cb-section-label px-3 py-1">Jobs ({matches.jobs.length})</h2>
							{#each matches.jobs as job (job.id)}
								<button type="button" class="block w-full rounded-xl px-3 py-2.5 text-left wrap-anywhere hover:bg-brand-soft"
									onclick={() => { close(); toggle.focus(); demo.openJobDrawer(job.id); }}>
									<span class="block font-semibold">{job.title}</span>
									<span class="text-sm text-muted">{demo.getProperty(job.propertyId)?.street} · {job.jobNumber}</span>
									<span class="block text-sm text-muted">{formatJobDate(job.date)} · {formatWindow(job.startHour, job.durationHours)}</span>
								</button>
							{/each}
						{/if}
						{#if matches.customers.length}
							<h2 class="cb-section-label px-3 py-1">Customers ({matches.customers.length})</h2>
							{#each matches.customers as customer (customer.id)}
								<a class="block rounded-xl px-3 py-2.5 wrap-anywhere hover:bg-brand-soft"
									href="/demo/customers?property={customer.id}" onclick={close}>
									<span class="block font-semibold">{customer.customerName}</span>
									<span class="text-sm text-muted">{customer.street} · {customer.customerPhone}</span>
								</a>
							{/each}
						{/if}
					</div>
				{:else}
					<p class="hidden px-3 py-2 text-[15px] text-muted min-[1120px]:block">Look up a name, address, phone number or job.</p>
					<PillNav {items} current={page.url.pathname} onselect={close} class="grid grid-cols-2 gap-1 min-[1120px]:hidden" />
					{#if demo.features.mobileCrewApp || demo.features.printSheets}
						<div class="flex flex-wrap gap-2 border-t border-border pt-3">
							{#if demo.features.mobileCrewApp}
								<a class="cb-btn cb-btn-secondary grow" href="/demo/crew" onclick={close}>{demo.termSingular} view</a>
							{/if}
							{#if demo.features.printSheets}
								<a class="cb-btn cb-btn-secondary grow" href="/demo/print" onclick={close}>Print sheets</a>
							{/if}
						</div>
					{/if}
				{/if}
			</div>
		{/if}
	</div>
</header>
