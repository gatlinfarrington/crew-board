<script lang="ts">
	import { goto } from '$app/navigation';
	import BrandMark from '#lib/components/ui/BrandMark.svelte';
	import { BRAND } from '#lib/config/brand.ts';
	import { getApiBaseUrl } from '#lib/api/client.ts';
	import { auth } from '#lib/stores/auth.svelte.ts';
	import { ArrowLeft, KeyRound, Lock, LogIn, ShieldCheck } from '@lucide/svelte';

	let tenantSlug = $state(auth.tenantSlug || 'sonoranridge');
	let email = $state('');
	let password = $state('');
	let mfaCode = $state('');

	$effect(() => {
		if (!auth.initialized) {
			void auth.refresh().then((ok) => {
				if (ok) void goto('/app');
			});
		} else if (auth.authenticated) {
			void goto('/app');
		}
	});

	async function handleSubmit(event: SubmitEvent) {
		event.preventDefault();
		auth.setTenantSlug(tenantSlug);
		const ok = await auth.login(email, password, auth.mfaRequired ? mfaCode : undefined);
		if (ok) {
			await goto('/app');
		}
	}
</script>

<svelte:head>
	<title>Sign in — {BRAND.name}</title>
</svelte:head>

<main class="min-h-screen bg-bg px-4 py-8 text-ink sm:px-6 sm:py-14">
	<div class="mx-auto mb-6 flex max-w-md items-center justify-between text-sm text-muted">
		<a href="/" class="inline-flex min-h-10 items-center gap-1.5 font-semibold text-brand hover:underline">
			<ArrowLeft class="size-4" aria-hidden="true" />
			<span>Back to {BRAND.name}</span>
		</a>
		<a href="/demo/board" class="font-semibold text-ink hover:text-brand">
			Try offline demo
		</a>
	</div>

	<section class="cb-card mx-auto max-w-md p-6 sm:p-8">
		<div class="border-b border-border pb-5">
			<BrandMark />
			<h1 class="mt-4 text-2xl font-bold text-ink">
				{auth.mfaRequired ? 'Enter verification code' : 'Sign in to your shop'}
			</h1>
			<p class="mt-1 text-sm text-muted">
				{auth.mfaRequired
					? 'Enter the 6-digit code from your authenticator app or a recovery code.'
					: 'Connect to your live CrewBoard workspace with your shop email and password.'}
			</p>
		</div>

		{#if auth.error}
			<div
				role="alert"
				class="mt-4 rounded-xl border border-danger/30 bg-danger/5 px-3.5 py-2.5 text-sm font-medium text-danger"
			>
				{auth.error}
			</div>
		{/if}

		<form onsubmit={handleSubmit} class="mt-5 space-y-4">
			<label class="block">
				<span class="cb-label">Workspace subdomain</span>
				<div class="mt-1 flex items-center gap-2">
					<input
						bind:value={tenantSlug}
						required
						autocomplete="organization"
						placeholder="sonoranridge"
						type="text"
						class="cb-input"
					/>
					<span class="shrink-0 text-sm text-muted">.{BRAND.domain}</span>
				</div>
			</label>

			<label class="block">
				<span class="cb-label">Email address</span>
				<input
					bind:value={email}
					required
					autocomplete="email"
					placeholder="owner@sonoranridge.com"
					type="email"
					class="cb-input mt-1"
				/>
			</label>

			<label class="block">
				<span class="cb-label">Password</span>
				<input
					bind:value={password}
					required
					autocomplete="current-password"
					type="password"
					class="cb-input mt-1"
				/>
			</label>

			{#if auth.mfaRequired}
				<label class="block">
					<span class="cb-label flex items-center gap-1.5">
						<ShieldCheck class="size-4 text-brand" aria-hidden="true" />
						<span>Authenticator or recovery code</span>
					</span>
					<input
						bind:value={mfaCode}
						required
						autocomplete="one-time-code"
						placeholder="123456 or ABCD-EFGH"
						type="text"
						class="cb-input mt-1 font-mono tracking-wider"
					/>
				</label>
			{/if}

			<button
				type="submit"
				disabled={auth.loading}
				class="cb-btn cb-btn-primary w-full"
			>
				{#if auth.mfaRequired}
					<KeyRound class="size-4" aria-hidden="true" />
					<span>{auth.loading ? 'Verifying…' : 'Verify and sign in'}</span>
				{:else}
					<LogIn class="size-4" aria-hidden="true" />
					<span>{auth.loading ? 'Signing in…' : 'Sign in'}</span>
				{/if}
			</button>
		</form>

		<div class="cb-card-muted mt-6 p-3.5 text-xs text-muted">
			<div class="flex items-center gap-1.5 font-semibold text-ink">
				<Lock class="size-3.5 text-brand" aria-hidden="true" />
				<span>API endpoint</span>
			</div>
			<p class="mt-1 break-all font-mono">{getApiBaseUrl()}</p>
			<p class="mt-1.5">
				Want to explore without a backend?
				<a href="/demo/board" class="font-semibold text-brand hover:underline">Open the offline demo</a>.
			</p>
		</div>
	</section>
</main>
