import type { PropertyAddress } from '#lib/types/fsm.ts';

export interface LatLng {
	lat: number;
	lng: number;
}

export const SHOP_HQ: LatLng & { label: string; address: string } = {
	lat: 33.438,
	lng: -112.012,
	label: 'Shop Yard',
	address: '24th St & University, Phoenix, AZ'
};

// Real street coordinates for the 15 sample properties so the demo map renders instantaneously
const SEED_PROPERTY_COORDS: Record<string, LatLng> = {
	'prop-1': { lat: 33.5092, lng: -111.9776 }, // 4820 E Camelback Rd, Phoenix
	'prop-2': { lat: 33.5446, lng: -111.9261 }, // 7341 N Scottsdale Rd, Scottsdale
	'prop-3': { lat: 33.4148, lng: -111.9035 }, // 1922 E Apache Blvd, Tempe
	'prop-4': { lat: 33.3025, lng: -111.7556 }, // 2615 S Val Vista Dr, Gilbert
	'prop-5': { lat: 33.3932, lng: -111.8602 }, // 1408 W Southern Ave, Mesa
	'prop-6': { lat: 33.5262, lng: -112.0475 }, // 6104 N 16th St, Phoenix
	'prop-7': { lat: 33.3061, lng: -111.8576 }, // 955 W Chandler Blvd, Chandler
	'prop-8': { lat: 33.4949, lng: -111.9034 }, // 8219 E Indian School Rd, Scottsdale
	'prop-9': { lat: 33.6384, lng: -112.1825 }, // 5740 W Bell Rd, Glendale
	'prop-10': { lat: 33.3791, lng: -111.7595 }, // 3312 E Baseline Rd, Mesa
	'prop-11': { lat: 33.5818, lng: -111.9776 }, // 10440 N Tatum Blvd, Paradise Valley
	'prop-12': { lat: 33.4656, lng: -112.0704 }, // 215 E McDowell Rd, Phoenix
	'prop-13': { lat: 33.3854, lng: -111.9261 }, // 4190 S Rural Rd, Tempe
	'prop-14': { lat: 33.321, lng: -111.7545 }, // 1645 E Ray Rd, Gilbert
	'prop-15': { lat: 33.5532, lng: -112.1202 } // 2809 W Northern Ave, Phoenix
};

const CITY_FALLBACKS: Record<string, LatLng> = {
	phoenix: { lat: 33.4484, lng: -112.074 },
	scottsdale: { lat: 33.4942, lng: -111.9261 },
	'paradise valley': { lat: 33.5312, lng: -111.9426 },
	tempe: { lat: 33.4255, lng: -111.94 },
	mesa: { lat: 33.4152, lng: -111.8315 },
	chandler: { lat: 33.3062, lng: -111.8413 },
	gilbert: { lat: 33.3528, lng: -111.789 },
	glendale: { lat: 33.5387, lng: -112.186 },
	peoria: { lat: 33.5806, lng: -112.2374 }
};

export function coordsForProperty(prop: PropertyAddress | undefined): LatLng | null {
	if (!prop) return null;
	if (typeof prop.lat === 'number' && typeof prop.lng === 'number') {
		return { lat: prop.lat, lng: prop.lng };
	}
	return SEED_PROPERTY_COORDS[prop.id] ?? null;
}

export function fallbackCoordsForProperty(prop: PropertyAddress | undefined): LatLng {
	if (!prop) return SHOP_HQ;
	return CITY_FALLBACKS[prop.city.trim().toLowerCase()] ?? SHOP_HQ;
}

const geocodeCache = new Map<string, LatLng | null>();

/**
 * Resolves a real street address to lat/lng via OpenStreetMap Nominatim (free, no key).
 * Only called for newly entered addresses that don't already have coordinates.
 */
export async function geocodeProperty(prop: PropertyAddress): Promise<LatLng | null> {
	const key = `${prop.street}|${prop.city}|${prop.state}|${prop.zip}`.toLowerCase();
	if (geocodeCache.has(key)) return geocodeCache.get(key) ?? null;

	const query = `${prop.street}, ${prop.city}, ${prop.state} ${prop.zip}`;
	try {
		const res = await fetch(
			`https://nominatim.openstreetmap.org/search?format=json&limit=1&q=${encodeURIComponent(query)}`,
			{ headers: { Accept: 'application/json' } }
		);
		if (!res.ok) return null;
		const data = (await res.json()) as Array<{ lat: string; lon: string }>;
		const hit = data[0];
		if (!hit) {
			geocodeCache.set(key, null);
			return null;
		}
		const coords = { lat: Number(hit.lat), lng: Number(hit.lon) };
		if (Number.isNaN(coords.lat) || Number.isNaN(coords.lng)) return null;
		geocodeCache.set(key, coords);
		return coords;
	} catch {
		return null;
	}
}

export function haversineMiles(a: LatLng, b: LatLng): number {
	const toRad = (deg: number) => (deg * Math.PI) / 180;
	const R = 3958.8;
	const dLat = toRad(b.lat - a.lat);
	const dLng = toRad(b.lng - a.lng);
	const sinLat = Math.sin(dLat / 2);
	const sinLng = Math.sin(dLng / 2);
	const h = sinLat * sinLat + Math.cos(toRad(a.lat)) * Math.cos(toRad(b.lat)) * sinLng * sinLng;
	// 1.24 factor approximates road distance vs. straight-line distance
	return 2 * R * Math.asin(Math.sqrt(h)) * 1.24;
}
