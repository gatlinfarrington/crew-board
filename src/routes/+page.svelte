<script lang="ts">
	import BrandMark from '#lib/components/ui/BrandMark.svelte';
	import AuditFormSection from '#lib/components/landing/AuditFormSection.svelte';
	import SchedulePreview from '#lib/components/landing/SchedulePreview.svelte';
	import HeroSection from '#lib/components/landing/HeroSection.svelte';
	import LandingNav from '#lib/components/landing/LandingNav.svelte';
	import PricingSection from '#lib/components/landing/PricingSection.svelte';
	import QuestionsSection from '#lib/components/landing/QuestionsSection.svelte';
	import { BRAND } from '#lib/config/brand.ts';
	import { HERO } from '#lib/data/landing.ts';
</script>

<svelte:head>
	<meta name="description" content="{BRAND.tagline}. {HERO.intro}" />
</svelte:head>

<div class="min-h-screen bg-paper text-ink">
	<LandingNav />
	<main>
		<HeroSection />
		<SchedulePreview />
		<PricingSection />
		<QuestionsSection />
		<AuditFormSection />
	</main>

	<footer class="border-t border-border bg-surface py-8">
		<div
			class="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-4 px-4 text-sm text-muted sm:px-6"
		>
			<div class="text-ink"><BrandMark /></div>
			<p>Made in the USA 🇺🇸</p>
		</div>
	</footer>
</div>
