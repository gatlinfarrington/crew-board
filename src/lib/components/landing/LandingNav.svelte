<script lang="ts">
	import BrandMark from '#lib/components/ui/BrandMark.svelte';
	import PillNav from '#lib/components/ui/PillNav.svelte';
	import { BRAND } from '#lib/config/brand.ts';
	import { HERO, LANDING_LINKS } from '#lib/data/landing.ts';
	import { ArrowUpRight, Menu, Phone, X } from '@lucide/svelte';
	import { prefersReducedMotion } from 'svelte/motion';
	import { fly } from 'svelte/transition';

	let open = $state(false);
	let header: HTMLElement;
	let toggle: HTMLButtonElement;
	const items = [...LANDING_LINKS, { href: '#audit', label: 'Contact' }];
	let current = $state('');
	const phoneHref = `tel:${BRAND.phone.replace(/[^\d+]/g, '')}`;

	function trackSection() {
		const atEnd = window.scrollY + window.innerHeight >= document.documentElement.scrollHeight - 2;
		const section = items.findLast(({ href }) => {
			const top = document.getElementById(href.slice(1))?.getBoundingClientRect().top;
			return top !== undefined && top <= Math.max(120, window.innerHeight * 0.3);
		});
		current = atEnd ? '#audit' : section?.href ?? '#before-after';
	}

	$effect(trackSection);

	function dismiss(event: Event) {
		if (open && !header.contains(event.target as Node)) open = false;
	}
</script>

<svelte:window
	onscroll={trackSection}
	onresize={trackSection}
	onpointerdown={dismiss}
	onfocusin={dismiss}
	onkeydown={(event) => {
		if (open && event.key === 'Escape') {
			open = false;
			toggle.focus();
		}
	}}
/>

<header
	bind:this={header}
	class="sticky top-0 z-30 mx-auto w-[calc(100%-1.5rem)] max-w-[1120px] pt-3 sm:w-[94%] sm:pt-5"
>
	<div class="cb-nav-shell flex items-center justify-between gap-2 py-2 pr-2 pl-4 sm:py-2.5 sm:pr-2.5 sm:pl-6">
		<BrandMark />
		<PillNav {items} {current} class="hidden items-center gap-1 min-[960px]:flex" />
		<div class="flex items-center gap-2">
			<a
				href={phoneHref}
				class="hidden items-center gap-1.5 rounded-full px-3 py-2 text-sm font-semibold text-ink hover:bg-brand-soft hover:text-brand min-[640px]:inline-flex"
			>
				<Phone class="size-4 text-brand" aria-hidden="true" />
				<span class="tabular-nums">{BRAND.phone}</span>
			</a>
			<a
				href="/login"
				class="hidden items-center rounded-full px-3 py-2 text-sm font-semibold text-ink hover:bg-brand-soft hover:text-brand min-[640px]:inline-flex"
			>
				Sign in
			</a>
			<a
				href="/demo/board"
				class="cb-btn cb-btn-primary cb-btn-pill hidden px-5 min-[470px]:inline-flex"
			>
				{HERO.demo} <ArrowUpRight size={17} />
			</a>
			<button
				bind:this={toggle}
				type="button"
				class="cb-btn cb-btn-pill cb-btn-subtle min-[960px]:hidden"
				aria-expanded={open}
				onclick={() => (open = !open)}
			>
				{#if open}<X size={17} /> Close{:else}<Menu size={17} /> Menu{/if}
			</button>
		</div>
	</div>
	{#if open}
		<div
			transition:fly={{ y: -10, duration: prefersReducedMotion.current ? 0 : 175 }}
			class="cb-card absolute inset-x-0 top-full mt-2 max-h-[calc(100dvh-7rem)] overflow-auto p-3 shadow-lg min-[960px]:hidden"
		>
			<PillNav {items} {current} onselect={() => (open = false)} class="grid gap-1">
				<a
					class="cb-btn cb-btn-secondary cb-btn-pill mt-1"
					href={phoneHref}
				>
					<Phone class="size-4 text-brand" aria-hidden="true" />
					Call or text {BRAND.phone}
				</a>
				<a class="cb-btn cb-btn-primary cb-btn-pill min-[470px]:hidden" href="/demo/board">
					{HERO.demo}
				</a>
			</PillNav>
		</div>
	{/if}
</header>
