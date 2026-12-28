import type { Attachment } from 'svelte/attachments';

export const GLIDE_EASING = 'cubic-bezier(0.22, 0.8, 0.2, 1)';

export function prefersReducedMotion(): boolean {
	return (
		typeof window !== 'undefined' &&
		window.matchMedia('(prefers-reduced-motion: reduce)').matches
	);
}

/**
 * Svelte 5 attachment that slides a single background pill smoothly behind the active
 * `[aria-pressed="true"]` button inside any segmented control (`role="group"`).
 * GPU-friendly transform positioning with zero first-paint jump and automatic
 * ResizeObserver / MutationObserver / font-load re-measurement.
 */
export const glideTrack: Attachment<HTMLElement> = (node) => {
	const thumb = document.createElement('span');
	thumb.className = 'cb-glide-thumb';
	thumb.setAttribute('aria-hidden', 'true');
	node.prepend(thumb);

	let hasPositioned = false;
	let rafId = 0;

	function measure(instant = false) {
		const active = node.querySelector<HTMLElement>('[aria-pressed="true"]');
		if (!active) {
			thumb.style.opacity = '0';
			return;
		}

		const x = active.offsetLeft;
		const y = active.offsetTop;
		const w = active.offsetWidth;
		const h = active.offsetHeight;
		if (w === 0 || h === 0) return;

		if (instant || !hasPositioned || prefersReducedMotion()) {
			thumb.style.transition = 'none';
		}

		thumb.style.setProperty('--gx', `${x}px`);
		thumb.style.setProperty('--gy', `${y}px`);
		thumb.style.setProperty('--gw', `${w}px`);
		thumb.style.setProperty('--gh', `${h}px`);
		thumb.style.opacity = '1';
		node.dataset.glideReady = 'true';

		if (instant || !hasPositioned) {
			// Flush initial geometry before enabling transitions
			void thumb.offsetWidth;
			thumb.style.transition = '';
			hasPositioned = true;
		}
	}

	function scheduleMeasure(instant = false) {
		cancelAnimationFrame(rafId);
		rafId = requestAnimationFrame(() => measure(instant));
	}

	scheduleMeasure(true);

	const ro = new ResizeObserver(() => scheduleMeasure(true));
	ro.observe(node);

	const mo = new MutationObserver(() => scheduleMeasure(false));
	mo.observe(node, {
		subtree: true,
		childList: true,
		attributes: true,
		attributeFilter: ['aria-pressed']
	});

	if (typeof document !== 'undefined' && document.fonts?.ready) {
		document.fonts.ready.then(() => scheduleMeasure(true));
	}

	return () => {
		cancelAnimationFrame(rafId);
		ro.disconnect();
		mo.disconnect();
		delete node.dataset.glideReady;
		thumb.remove();
	};
};

/**
 * Gently slides a calendar/schedule container horizontally in the direction stepped (`-1` or `+1`).
 */
export function animateStepSlide(node: HTMLElement | null | undefined, dir: number, distance = 26) {
	if (!node || !dir || prefersReducedMotion()) return;
	node.animate(
		[
			{ transform: `translate3d(${dir * distance}px, 0, 0)`, opacity: 0.3 },
			{ transform: 'translate3d(0, 0, 0)', opacity: 1 }
		],
		{ duration: 290, easing: GLIDE_EASING }
	);
}
