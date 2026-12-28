<script lang="ts">
	import { BRAND } from '#lib/config/brand.ts';
	import { PRICING_TIERS } from '#lib/data/landing.ts';
	import { Check } from '@lucide/svelte';

	const telHref = `tel:${BRAND.phone.replace(/\D/g, '')}`;
</script>

<section id="pricing" class="mx-auto max-w-5xl px-5 py-16 sm:px-8 sm:py-24">
	<div class="text-center">
		<h2 class="cb-heading">Monthly pricing</h2>
		<p class="mt-3 text-lg text-balance text-muted">
			Flat pricing for up to 15 people. No per-tech fees. Cancel anytime.
		</p>
	</div>
	<div class="mt-10 grid divide-y divide-border rounded-3xl border border-border bg-surface md:grid-cols-2 md:divide-x md:divide-y-0">
		{#each PRICING_TIERS as tier (tier.name)}
			<div class="p-6 sm:p-8">
				<h3 class="text-xl font-bold text-brand">{tier.name}</h3>
				<p class="mt-1 text-muted">{tier.subtitle}</p>
				<p class="mt-6 text-muted">
					<strong class="text-4xl font-bold tracking-[-0.055em] text-ink">{tier.price}</strong> / month
				</p>
				<ul class="mt-6 space-y-3 text-[15px]">
					{#each tier.features as feature (feature)}
						<li class="flex items-start gap-2.5">
							<Check class="mt-0.5 size-[18px] shrink-0 text-brand" aria-hidden="true" />
							<span>{feature}</span>
						</li>
					{/each}
				</ul>
			</div>
		{/each}
	</div>
	<p class="mt-5 text-center text-sm text-balance text-muted">
		$299 one-time setup fee — waived with annual billing. Need more than 15 people or ongoing custom work?
		<a href={telHref} class="font-semibold text-brand hover:underline">Call us</a> for a quote.
	</p>
</section>
