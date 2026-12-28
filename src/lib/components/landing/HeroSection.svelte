<script lang="ts">
	import neighborhood from '#lib/assets/neighborhood.svg';
	import { BRAND } from '#lib/config/brand.ts';
	import { HERO } from '#lib/data/landing.ts';
	import { ArrowRight, Phone } from '@lucide/svelte';

	const phoneHref = `tel:${BRAND.phone.replace(/[^\d+]/g, '')}`;
</script>

<section class="hero relative isolate text-center">
	<img class="scene" width="1600" height="360" src={neighborhood} alt="" fetchpriority="high" />
	<div class="mx-auto px-4">
		<h1 class="font-display leading-[0.98] font-[540] tracking-[-0.055em]">
			Simple dispatch for crews<br />who hate bloated software.
		</h1>
		<p class="mx-auto mt-5 max-w-[38rem] text-lg leading-[1.5] text-balance text-muted sm:mt-6 sm:text-xl">
			{HERO.intro}
		</p>
		<div class="mt-7 flex flex-wrap items-center justify-center gap-3">
			<a href="/demo/board" class="cb-btn cb-btn-primary cb-btn-pill cb-btn-lg group shadow-sm">
				{HERO.demo} <ArrowRight class="size-5 transition-transform group-hover:translate-x-0.5" />
			</a>
			<a href="#audit" class="cb-btn cb-btn-secondary cb-btn-pill cb-btn-lg">Free walkthrough</a>
		</div>
		<p class="mt-4 inline-flex flex-wrap items-center justify-center gap-x-2.5 gap-y-1 rounded-full bg-paper/90 px-4 py-1 text-sm text-muted">
			<span>No sign-up needed</span>
			<span aria-hidden="true">·</span>
			<a
				href={phoneHref}
				class="inline-flex items-center gap-1.5 font-semibold text-brand hover:underline"
			>
				<Phone class="size-3.5" aria-hidden="true" />
				<span>Call or text <span class="tabular-nums">{BRAND.phone}</span></span>
			</a>
		</p>
	</div>
</section>

<style>
	.hero {
		padding-block: clamp(4.25rem, 5.5vw, 6rem) clamp(5rem, 6.5vw, 8rem);
		overflow: clip;
	}
	h1 {
		font-size: clamp(2.2rem, 8.2vw, 4.9rem);
	}
	.scene {
		position: absolute;
		z-index: -1;
		bottom: -1px;
		left: 50%;
		width: 100%;
		max-width: 2000px;
		transform: translateX(-50%);
	}
	@media (min-width: 2000px) {
		.scene {
			mask-image: linear-gradient(to right, transparent, black 6% 94%, transparent);
		}
		.hero {
			background: linear-gradient(transparent calc(100% - 95px), var(--color-field));
		}
	}
	@media (max-width: 940px) {
		.hero {
			padding-block: 3.75rem 14vw;
		}
		.hero p:first-of-type {
			max-width: min(74vw, 34rem);
		}
	}
	@media (max-width: 640px) {
		.hero {
			padding-block: 3.5rem 20vw;
		}
		.hero p:first-of-type {
			max-width: 25rem;
		}
		.scene {
			width: 108%;
			max-width: none;
		}
		.hero > div > div > a {
			font-size: 0.95rem;
			padding-inline: 1rem;
		}
	}
	@media (max-width: 365px) {
		.hero > div > div > a {
			width: 100%;
		}
	}
</style>
