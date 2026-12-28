<script lang="ts">
	import { prefersReducedMotion } from 'svelte/motion';
	import type { Snippet } from 'svelte';

	let { items, current, onselect, class: classes, children }: {
		items: readonly { href: string; label: string; count?: number }[];
		current: string;
		onselect?: () => void;
		class: string;
		children?: Snippet;
	} = $props();

	let nav: HTMLElement;
	let pill: HTMLSpanElement;
	let hover = $state('');
	let focused = $state('');
	let target = $derived(focused || hover || current);
	let movement: Animation | undefined;

	// Measure real link widths, including request counts, then animate only the transform.
	function position(link: HTMLElement | undefined, animate: boolean) {
		if (!link?.offsetWidth) {
			pill.style.opacity = '0';
			return;
		}
		const from = pill.getBoundingClientRect();
		const visible = pill.style.opacity === '1';
		movement?.cancel();
		pill.style.width = `${link.offsetWidth}px`;
		pill.style.height = `${link.offsetHeight}px`;
		pill.style.transform = `translate(${link.offsetLeft}px, ${link.offsetTop}px)`;
		pill.style.opacity = '1';
		if (!animate || !visible || prefersReducedMotion.current) return;
		const to = pill.getBoundingClientRect();
		const x = from.left - to.left;
		const y = from.top - to.top;
		if (!x && !y && from.width === to.width) return;
		// Keep the bounce inside the bar even when skipping several tabs.
		const overshoot = Math.min(.12, 8 / Math.max(1, Math.hypot(x, y)));
		movement = pill.animate([
			{ transform: `translate(${link.offsetLeft + x}px, ${link.offsetTop + y}px) scaleX(${from.width / to.width})`, easing: 'cubic-bezier(.24,.65,.36,1)' },
			{ transform: `translate(${link.offsetLeft - x * overshoot}px, ${link.offsetTop - y * overshoot}px)`, offset: .58, easing: 'cubic-bezier(.22,0,.28,1.4)' },
			{ transform: pill.style.transform }
		], { duration: 420 });
	}

	$effect(() => {
		const index = items.findIndex(item => item.href === target);
		const links = nav.querySelectorAll('a[data-tab]');
		const link = links[index] as HTMLElement | undefined;
		position(link, true);
		const resize = new ResizeObserver(() => {
			if (!movement || movement.playState !== 'running') position(link, false);
		});
		resize.observe(nav);
		links.forEach(node => resize.observe(node));
		return () => resize.disconnect();
	});
</script>

<nav aria-label="Main" bind:this={nav} class="relative isolate {classes}" onpointerleave={() => hover = ''}>
	<span bind:this={pill} aria-hidden="true"
		class="pointer-events-none absolute top-0 left-0 -z-10 origin-left rounded-full bg-brand-soft opacity-0 transition-opacity"></span>
	{#each items as item (item.href)}
		<a href={item.href} data-tab
			aria-current={item.href === current ? (current.startsWith('#') ? 'location' : 'page') : undefined}
			data-sveltekit-preload-data={item.href === '/demo/board' ? 'tap' : 'hover'}
			onpointerenter={event => { if (event.pointerType === 'mouse') { focused = ''; hover = item.href; } }}
			onfocus={event => { if (event.currentTarget.matches(':focus-visible')) { hover = ''; focused = item.href; } }}
			onblur={() => focused = ''}
			onclick={onselect}
			class="cb-pill-tab gap-1.5 hover:bg-transparent aria-[current]:text-brand {target === item.href ? 'text-brand' : ''}">
			{item.label}
			{#if item.count}
				<span class="min-w-5 rounded-full bg-brand px-1.5 text-center text-xs leading-5 font-bold text-white">{item.count}</span>
			{/if}
		</a>
	{/each}
	{@render children?.()}
</nav>
