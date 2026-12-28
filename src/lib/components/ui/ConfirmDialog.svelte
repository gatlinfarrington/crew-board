<script lang="ts">
	let { title, description, confirm, cancel = 'Cancel', onconfirm }: {
		title: string;
		description: string;
		confirm: string;
		cancel?: string;
		onconfirm: () => void;
	} = $props();

	let dialog: HTMLDialogElement;
	const id = $props.id();

	export function show() {
		dialog.showModal();
	}

	export function close() {
		dialog.close();
	}
</script>

<dialog bind:this={dialog} aria-label={title} aria-describedby={id}
	class="m-auto w-[calc(100%-2rem)] max-w-sm rounded-2xl bg-surface p-6 text-ink shadow-2xl backdrop:bg-ink/35 print:hidden">
	<h2 class="text-xl font-bold">{title}</h2>
	<p {id} class="mt-2 text-muted">{description}</p>
	<div class="mt-6 flex flex-wrap gap-2">
		<button type="button" class="cb-btn cb-btn-secondary grow" onclick={close}>{cancel}</button>
		<button type="button" class="cb-btn cb-btn-primary grow" onclick={() => { close(); onconfirm(); }}>{confirm}</button>
	</div>
</dialog>

<style>
	dialog[open] { animation: appear 150ms ease-out; }
	@keyframes appear {
		from { transform: scale(.97); opacity: 0; }
	}
</style>
