export const isBrowser = typeof window !== 'undefined';

export async function copyToClipboard(text: string): Promise<boolean> {
	if (!isBrowser || !navigator.clipboard) return false;
	try {
		await navigator.clipboard.writeText(text);
		return true;
	} catch {
		return false;
	}
}

export function buildAbsoluteUrl(path: string): string {
	if (!isBrowser) return path;
	return `${window.location.origin}${path}`;
}

export function googleMapsUrl(street: string, city: string, state: string, zip: string): string {
	const query = encodeURIComponent(`${street}, ${city}, ${state} ${zip}`);
	return `https://www.google.com/maps/search/?api=1&query=${query}`;
}

export function downloadCsv(
	filename: string,
	headers: string[],
	rows: Array<Array<string | number>>
): void {
	if (!isBrowser) return;

	const escapeCell = (val: string | number) => `"${String(val ?? '').replace(/"/g, '""')}"`;
	const lines = [
		headers.map(escapeCell).join(','),
		...rows.map((row) => row.map(escapeCell).join(','))
	];

	const blob = new Blob([lines.join('\n')], { type: 'text/csv;charset=utf-8;' });
	const url = URL.createObjectURL(blob);
	const link = document.createElement('a');
	link.href = url;
	link.download = filename;
	document.body.appendChild(link);
	link.click();
	document.body.removeChild(link);
	URL.revokeObjectURL(url);
}
