<script lang="ts">
	import { BRAND } from '#lib/config/brand.ts';
	import FieldSelect from '#lib/components/ui/FieldSelect.svelte';
	import { AUDIT_TEAM_SIZES, AUDIT_TRADES } from '#lib/data/landing.ts';
	import { ArrowRight, CheckCircle2 } from '@lucide/svelte';

	let submitted = $state(false);
</script>

<section id="audit" class="bg-field">
	<div class="mx-auto grid max-w-6xl items-start gap-8 px-5 py-16 sm:px-8 sm:py-24 lg:grid-cols-[1fr_1.3fr] lg:gap-16">
		<div class="lg:pt-6">
			<h2 class="cb-heading">Want to see how it works for your shop?</h2>
			<p class="mt-4 max-w-md text-lg leading-relaxed text-muted">
				In a free 20-minute walkthrough, we’ll show you how to take a request, schedule a job, and get the details to your crew.
			</p>
			<a class="mt-5 inline-block font-semibold text-brand underline underline-offset-4" href="mailto:{BRAND.supportEmail}">{BRAND.supportEmail}</a>
		</div>
		{#if submitted}
			<div class="cb-card p-7" role="status">
				<CheckCircle2 class="mb-3 text-brand" />
				<h3 class="text-xl font-bold">Walkthrough request complete</h3>
				<p class="mt-2 text-muted">This is a practice form. Nothing was sent or booked.</p>
				<button type="button" class="cb-btn cb-btn-secondary mt-5" onclick={() => submitted = false}>Back to the form</button>
			</div>
		{:else}
			<form class="cb-card grid gap-4 p-5 sm:grid-cols-2 sm:p-7" onsubmit={(event) => { event.preventDefault(); submitted = true; }}>
				<p class="text-sm text-muted sm:col-span-2">Demo form only. Use sample details. Nothing will be sent.</p>
				<label class="cb-label">Your name<input required pattern=".*\S.*" class="cb-input mt-1.5 font-normal" /></label>
				<label class="cb-label">Business name<input required pattern=".*\S.*" class="cb-input mt-1.5 font-normal" /></label>
				<label class="cb-label sm:col-span-2">Phone or email<input required pattern=".*\S.*" class="cb-input mt-1.5 font-normal" /></label>
				<FieldSelect label="Trade" placeholder="Choose a trade"
					options={AUDIT_TRADES.map(value => ({ value, label: value }))} />
				<FieldSelect label="Team size" placeholder="Choose a size"
					options={AUDIT_TEAM_SIZES.map(value => ({ value, label: value }))} />
				<label class="cb-label sm:col-span-2">What would you like to see? (optional)
					<textarea rows="2" class="cb-textarea mt-1.5 font-normal"></textarea>
				</label>
				<button class="cb-btn cb-btn-primary cb-btn-pill justify-self-start sm:col-span-2" type="submit">
					Request a walkthrough <ArrowRight size={17} />
				</button>
			</form>
		{/if}
	</div>
</section>
