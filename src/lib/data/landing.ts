import { BRAND } from '#lib/config/brand.ts';

export const HERO = {
	intro:
		'Dispatch, printable crew sheets, and live customer updates in one simple place. Flat monthly pricing—no per-tech fees, no bloated menus, no 12-month contracts.',
	demo: 'Try the demo',
	note: 'No sign-up needed · Flat rate for up to 15 people'
};

export const LANDING_LINKS = [
	{ href: '#before-after', label: 'How it works' },
	{ href: '#pricing', label: 'Pricing' },
	{ href: '#about', label: 'Common questions' }
];

export const PREVIEW_JOBS = [
	{
		time: '8:00 AM', title: 'Water heater repair', address: '4820 E Camelback Rd',
		crew: 'Alex & Joe', initials: 'AJ', status: 'done'
	},
	{
		time: '10:00 AM', title: 'Kitchen sink installation', address: '1922 E Apache Blvd',
		crew: 'Sam & Luis', initials: 'SL', status: 'in_progress'
	},
	{
		time: '1:00 PM', title: 'Drain cleaning', address: '215 E McDowell Rd',
		crew: 'Alex & Joe', initials: 'AJ', status: 'scheduled'
	}
] as const;

export const PREVIEW_VIEWS = [
	{
		label: 'Office', title: 'Today’s schedule', link: 'Open the schedule', href: '/demo/board',
		detail: 'Move a job to another crew or time. The crew’s schedule changes with it.'
	},
	{
		label: 'Crew', title: 'Alex & Joe’s stops', link: 'Open the crew view', href: '/demo/crew',
		detail: 'Crews can check the address, read gate instructions, and mark a job done from a phone.'
	},
	{
		label: 'Customer', title: 'Your service visit', link: 'Open a status link', href: '/status/demo',
		detail: 'Give customers a link to check their appointment time and job progress without calling the office.'
	}
];

export const PRICING_TIERS = [
	{
		name: 'Core',
		price: '$249',
		subtitle: 'For scheduling up to 15 people.',
		features: [
			'Daily, weekly, monthly, and map dispatch views',
			'Automatic crew assignments & time-off blocks',
			'Phone crew view (no app install) & print-ready crew sheets',
			'Customer records, gate codes & job history',
			'Branded request form & live customer status page',
			'One 30-min setup call + spreadsheet import included'
		]
	},
	{
		name: 'Pro',
		price: '$399',
		subtitle: 'For equipment, billing & customer updates.',
		features: [
			'Everything in Core',
			'Equipment checkouts & returns tracked on the board',
			'Revenue reports & job totals by crew',
			'Invoicing, payment tracking & QuickBooks-ready CSV exports',
			'Automated appointment reminders & “On my way” updates',
			'Custom checklists & trade presets'
		]
	}
];

export const PRICING_NOTE =
	'$299 one-time setup fee — waived with annual billing. Need more than 15 people or ongoing custom work? Call us for a quote.';

export const QUESTIONS = [
	{
		question: `Who is ${BRAND.name} for?`,
		answer: 'Small service businesses that send crews to different addresses each day. That includes plumbing, heating and cooling, restoration, carpet cleaning, and landscaping.'
	},
	{
		question: 'Do my crews need to install an app?',
		answer: 'No. They can open their schedule in a phone browser. If someone prefers paper, print a sheet with each stop, phone number, and access note before they leave.',
		href: '/demo/print', link: 'See a printable job sheet'
	},
	{
		question: 'How do new requests get on the schedule?',
		answer: 'Share your request form with customers. Each request goes to the office for review. You decide which ones become jobs and when to schedule them.',
		href: '/request', link: 'See the customer request form'
	},
	{
		question: 'Can customers read our notes?',
		answer: 'No. The customer link shows the appointment and job status. Your office notes, crew instructions, and gate codes stay off that page.'
	},
	{
		question: 'Can I try it with my team first?',
		answer: 'Yes. The demo opens a sample shop with jobs already on the schedule. Changes stay in your browser. You can start over in Settings at any time.',
		href: '/demo/board', link: HERO.demo
	}
];

export const AUDIT_TRADES = ['General contracting', 'Restoration & carpet care', 'HVAC & plumbing', 'Landscaping', 'Multiple trades', 'Other'];
export const AUDIT_TEAM_SIZES = ['1–4 people', '5–10 people', '11–15 people', '16+ people'];
