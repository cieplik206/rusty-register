/**
 * The admin panel's runtime: what every screen reads besides its own props.
 *
 * - Translations (`$t`, `$tc`) and named routes (`$route`), from the bootstrap file the server
 *   answers per locale (see `loadBootstrap`).
 * - The signed-in admin's permissions (`$can`) and the store context (`$core`), from the `panel`
 *   prop the server shares with every page.
 * - The small helpers the screens ported from MiniJinja use for Jinja's semantics: truthiness
 *   (`$truthy`), concatenation (`$cat`), iteration (`$iter`), and Jinja's and PHP's filters.
 *
 * Templates reach these as global properties (installed by `RuntimePlugin`); script code imports
 * them from `@admin/runtime`.
 */
import type { App, Component } from 'vue'
import { defineAsyncComponent, h } from 'vue'
import { usePage } from '@inertiajs/vue3'
import axios from 'axios'
import mitt from 'mitt'

/* -------------------------------------------------------------------------------------------- */
/* Types                                                                                          */
/* -------------------------------------------------------------------------------------------- */

// eslint-disable-next-line @typescript-eslint/no-explicit-any
export type Any = any
export type Dict = Record<string, Any>

export interface Bootstrap {
    locale: string
    fallback_locale: string
    /** Translation catalogs by `namespace::group`, the locale's lines over the fallback's. */
    messages: Record<string, Dict>
    /** Single lines outside the catalogs, by their full key. */
    lines: Record<string, string>
    /** Every named route's URI pattern, under the configured admin prefix. */
    routes: Record<string, string>
    base_url: string
}

export interface Currency {
    id: number
    code: string
    name: string
    symbol?: string | null
    decimal?: number | null
    group_separator?: string | null
    decimal_separator?: string | null
    currency_position?: string | null
}

export interface MenuItem {
    key: string
    name: string
    url: string
    icon: string
    active: boolean
    children: MenuItem[]
}

export interface PanelProps {
    csrf_token: string
    old: Dict | null
    admin: null | {
        id: number
        name: string
        email: string
        image: string | null
        image_url: string | null
        role: { id: number; name: string; permission_type: string } | null
        two_factor_enabled: boolean
    }
    /** `'all'` for a role with every permission, otherwise the granted ACL keys. */
    permissions: 'all' | string[]
    menu: MenuItem[]
    route: {
        name: string | null
        params: Dict
        url: string
        full_url: string
        previous_url: string | null
        query: Dict
    }
    ui: {
        locale: string
        direction: 'ltr' | 'rtl'
        dark: boolean
        sidebar_collapsed: boolean
        theme: string | null
        bootstrap_url: string
        /** Bagisto's logo through the image cache, beside the version in the account menu. */
        bagisto_logo_url?: string | null
        /** The shop theme's images the screens show, by path (`bagisto_asset($path, 'shop')`). */
        shop_assets?: Record<string, string>
    }
    app: { name: string; url: string; admin_url: string; base_url: string; debug: boolean; config?: Record<string, Any> }
    core: {
        version: string
        channels: Dict[]
        requested_channel: Dict | null
        current_channel: Dict | null
        locales: Dict[]
        current_locale: Dict | null
        requested_locale: Dict | null
        default_locale_code: string | null
        currencies: Currency[]
        base_currency: Currency | null
        max_upload_size: number
        admin_email: { name: string; email: string }
        configs: Dict
        view_data: Dict
        ai_models: { text: Dict[]; image: Dict[] }
        storage_url: string
        date_ranges?: { label: string; start: string; end: string }[]
    }
}

/* -------------------------------------------------------------------------------------------- */
/* Bootstrap: translations and routes                                                            */
/* -------------------------------------------------------------------------------------------- */

let boot: Bootstrap = { locale: 'en', fallback_locale: 'en', messages: {}, lines: {}, routes: {}, base_url: '' }

/** Loads the translations and routes of the panel's locale. The URL is versioned, so the
 * browser answers repeat loads from its cache. */
export async function loadBootstrap(url: string): Promise<void> {
    // A site-wide HTTP authentication challenge also protects the sign-in page's dictionary.
    const response = await fetch(url, {
        credentials: 'same-origin',
        headers: { Accept: 'application/json', 'X-Requested-With': 'XMLHttpRequest' },
    })
    if (!response.ok) {
        throw new Error(`The admin panel could not load ${url}: ${response.status}`)
    }
    boot = (await response.json()) as Bootstrap
}

/** Sets the bootstrap data directly (tests, and the SDK's own tests in add-ons). */
export function setBootstrap(data: Partial<Bootstrap>): void {
    boot = { ...boot, ...data }
}

export function bootstrapData(): Bootstrap {
    return boot
}

/* -------------------------------------------------------------------------------------------- */
/* Page props                                                                                    */
/* -------------------------------------------------------------------------------------------- */

/** The current page's props. */
export function $props(): Dict {
    return (usePage().props ?? {}) as Dict
}

const EMPTY_PANEL = {
    csrf_token: '',
    old: null,
    admin: null,
    permissions: [],
    menu: [],
    route: { name: null, params: {}, url: '', full_url: '', previous_url: null, query: {} },
    ui: { locale: 'en', direction: 'ltr', dark: false, sidebar_collapsed: false, theme: null, bootstrap_url: '' },
    app: { name: '', url: '', admin_url: 'admin', base_url: '', debug: false },
    core: {
        version: '',
        channels: [],
        requested_channel: null,
        current_channel: null,
        locales: [],
        current_locale: null,
        requested_locale: null,
        default_locale_code: null,
        currencies: [],
        base_currency: null,
        max_upload_size: 0,
        admin_email: { name: '', email: '' },
        configs: {},
        view_data: {},
        ai_models: { text: [], image: [] },
        storage_url: '',
    },
} satisfies PanelProps

/** What the server shares with every page: the admin, permissions, menu and store context. */
export function panel(): PanelProps {
    return ($props().panel as PanelProps | undefined) ?? EMPTY_PANEL
}

/* -------------------------------------------------------------------------------------------- */
/* Translations                                                                                  */
/* -------------------------------------------------------------------------------------------- */

function lookup(key: string): Any {
    if (key in boot.lines) {
        return boot.lines[key]
    }
    const [namespace, rest] = key.includes('::') ? key.split('::', 2) : ['*', key]
    const dot = rest.indexOf('.')
    const group = dot < 0 ? rest : rest.slice(0, dot)
    let value: Any = boot.messages[`${namespace}::${group}`]
    if (value === undefined) {
        return undefined
    }
    if (dot >= 0) {
        for (const segment of rest.slice(dot + 1).split('.')) {
            if (value === null || typeof value !== 'object') {
                return undefined
            }
            value = value[segment]
        }
    }
    return value
}

function ucfirst(value: string): string {
    return value.charAt(0).toUpperCase() + value.slice(1)
}

/** Laravel's replacements: `:key`, `:Key` and `:KEY`, longest keys first. */
export function makeReplacements(line: string, replace?: Dict | null): string {
    if (!replace) {
        return line
    }
    const keys = Object.keys(replace).sort((a, b) => b.length - a.length)
    for (const key of keys) {
        const value = $str(replace[key])
        line = line
            .split(`:${key}`).join(value)
            .split(`:${ucfirst(key)}`).join(ucfirst(value))
            .split(`:${key.toUpperCase()}`).join(value.toUpperCase())
    }
    return line
}

/** `trans($key, $replace)`: the line, with its replacements, or the key when there is none. */
/**
 * A translation that holds markup (`Customer <b>Notified</b>`), for `v-html`: the translation
 * files are the panel's own, and every replacement is escaped, so only their markup is markup.
 */
export function $tHtml(key: string, replace?: Dict | null): string {
    const escape = (value: Any) =>
        $str(value).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;').replace(/'/g, '&#039;')
    const escaped = replace ? Object.fromEntries(Object.entries(replace).map(([name, value]) => [name, escape(value)])) : replace
    return $t(key, escaped)
}

export function $t(key: string, replace?: Dict | null): string {
    const value = lookup(key)
    if (typeof value === 'string') {
        return makeReplacements(value, replace)
    }
    if (typeof value === 'number') {
        return String(value)
    }
    return key
}

/** The group of lines under `key` (`trans()` on a group), or `null`. */
export function $lines(key: string): Dict | null {
    const value = lookup(key)
    return value && typeof value === 'object' ? (value as Dict) : null
}

function choose(line: string, count: number): string {
    const segments = line.split('|')
    for (const segment of segments) {
        const match = segment.trim().match(/^([{[])([^}\]]*)[}\]]\s*(.*)$/s)
        if (!match) {
            continue
        }
        const [, open, inner, text] = match
        if (open === '{') {
            if (inner.split(',').some((v) => v.trim() === '*' || Number(v) === count)) {
                return text
            }
        } else {
            const [from, to] = inner.split(',').map((v) => v.trim())
            if ((from === '*' || count >= Number(from)) && (to === '*' || count <= Number(to))) {
                return text
            }
        }
    }
    const plain = segments.map((s) => s.trim().replace(/^[{[][^}\]]*[}\]]\s*/, ''))
    if (plain.length === 1) {
        return plain[0]
    }
    return count === 1 ? plain[0] : plain[1] ?? plain[0]
}

/** `trans_choice($key, $count, $replace)`. */
export function $tc(key: string, count: Any, replace?: Dict | null): string {
    const value = lookup(key)
    if (typeof value !== 'string') {
        return key
    }
    const number = Number(Array.isArray(count) ? count.length : count) || 0
    return makeReplacements(choose(value, number), { ...(replace ?? {}), count: String(number) })
}

/* -------------------------------------------------------------------------------------------- */
/* Routes                                                                                        */
/* -------------------------------------------------------------------------------------------- */

function encodeSegment(value: string): string {
    return encodeURIComponent(value).replace(/%2F/gi, '/').replace(/%40/g, '@').replace(/%3A/gi, ':').replace(/%2B/gi, '+')
}

/**
 * `route($name, $parameters, $absolute)`: the URL of a named route. A scalar or list fills its
 * placeholders in order; a map fills placeholders by name and adds the rest as the query string.
 */
export function $route(name: string, parameters?: Any, absolute = true): string {
    const pattern = boot.routes[name]
    if (pattern === undefined) {
        throw new Error(`Route [${name}] not defined.`)
    }
    const positional: string[] = []
    const named: Array<[string, string]> = []
    if (parameters !== undefined && parameters !== null) {
        if (Array.isArray(parameters)) {
            positional.push(...parameters.map((v) => $str(v)))
        } else if (typeof parameters === 'object') {
            for (const [key, value] of Object.entries(parameters)) {
                if (/^\d+$/.test(key)) {
                    positional.push($str(value))
                } else {
                    named.push([key, $str(value)])
                }
            }
        } else {
            positional.push($str(parameters))
        }
    }
    let path = pattern.replace(/\{([^}]+)\}/g, (_match, placeholder: string) => {
        const optional = placeholder.endsWith('?')
        const key = optional ? placeholder.slice(0, -1) : placeholder
        const index = named.findIndex(([k]) => k === key)
        let value: string | undefined
        if (index >= 0) {
            value = named.splice(index, 1)[0][1]
        } else if (positional.length) {
            value = positional.shift()
        }
        if (value === undefined) {
            if (optional) {
                return '\u0000'
            }
            throw new Error(`Missing required parameter for [Route: ${name}] [URI: ${pattern}] [Missing parameter: ${key}].`)
        }
        return encodeSegment(value)
    })
    path = path.replace(/\/?\u0000/g, '')
    const query = [...named, ...positional.map((value, index) => [String(index), value] as [string, string])]
    if (query.length) {
        path += '?' + query.map(([k, v]) => `${phpUrlencode(k)}=${phpUrlencode(v)}`).join('&')
    }
    if (!absolute) {
        return path
    }
    return boot.base_url.replace(/\/$/, '') + path
}

function escapeRegExp(text: string): string {
    return text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
}

/** Whether the current page's route is one of `patterns` (`admin.sales.*`). */
export function $routeIs(...patterns: string[]): boolean {
    const current = panel().route.name ?? ''
    return patterns.some((pattern) => new RegExp('^' + pattern.split('*').map(escapeRegExp).join('.*') + '$').test(current))
}

export function $currentRoute(): string | null {
    return panel().route.name
}

export const $request = {
    route(key: string): Any {
        return panel().route.params[key] ?? null
    },
    query(key?: string, fallback: Any = null): Any {
        const query = panel().route.query
        return key === undefined ? query : query[key] ?? fallback
    },
    input(key?: string, fallback: Any = null): Any {
        return $request.query(key, fallback)
    },
}

export function $requestQuery(key?: string, fallback: Any = null): Any {
    return $request.query(key, fallback)
}

export const $requestInput = $requestQuery

export function $requestHas(key: string): boolean {
    return key in panel().route.query
}

export function $urlCurrent(): string {
    return panel().route.url
}

export function $urlFull(): string {
    return panel().route.full_url
}

export function $urlPrevious(): string {
    return panel().route.previous_url ?? panel().route.url
}

/** `url($path)`: an absolute URL in the application. */
export function $url(path = '/'): string {
    return boot.base_url.replace(/\/$/, '') + '/' + String(path).replace(/^\//, '')
}

/* -------------------------------------------------------------------------------------------- */
/* Permissions and the signed-in admin                                                           */
/* -------------------------------------------------------------------------------------------- */

/** `bouncer()->hasPermission($permission)`: whether the admin's role grants the ACL key. The
 * server checks again on every request; this only decides what the screen offers. */
export function $can(permission: string): boolean {
    const permissions = panel().permissions
    return permissions === 'all' || (Array.isArray(permissions) && permissions.includes(permission))
}

export const $bouncer = {
    hasPermission: $can,
    canGrantPermissions(): boolean {
        return panel().permissions === 'all'
    },
    getGrantableAclItems(): Any {
        return $props().grantableAclItems ?? []
    },
}

export function $authUser(_guard = 'admin'): PanelProps['admin'] {
    return panel().admin
}

export function $authCheck(): boolean {
    return panel().admin !== null
}

/** The session's CSRF token, which every form and request sends. */
export function $csrf(): string {
    return panel().csrf_token || document.querySelector<HTMLMetaElement>('meta[name="csrf-token"]')?.content || ''
}

/** `old($key, $default)`: the input of the request that failed validation. */
export function $old(key?: string, fallback: Any = null): Any {
    const old = panel().old
    if (!key) {
        return old ?? fallback
    }
    if (!old) {
        return fallback
    }
    const value = $get(old, key.replace(/\[(\w*)\]/g, '.$1').replace(/\.$/, ''))
    return value === undefined || value === null ? fallback : value
}

/** The validation errors the server answered for the current page, by field. */
export function $errors(): Dict {
    return ($props().errors as Dict | undefined) ?? {}
}

/**
 * `@error('key')`'s message: the first error of a field, `*` matching any segment
 * (`options.*.swatch_value`), or `''`.
 */
export function $error(key: string): string {
    const errors = $errors()
    const pattern = new RegExp('^' + key.split('*').map(escapeRegExp).join('[^.]+') + '$')
    for (const [name, value] of Object.entries(errors)) {
        if (name === key || pattern.test(name)) {
            return Array.isArray(value) ? $str(value[0]) : $str(value)
        }
    }
    return ''
}

/* -------------------------------------------------------------------------------------------- */
/* Store context: core()                                                                         */
/* -------------------------------------------------------------------------------------------- */

function core(): PanelProps['core'] {
    return panel().core
}

function localeTag(): string {
    return (panel().ui.locale || 'en').replace(/_/g, '-')
}

/** Formats an amount in a currency the way the store's currency settings say. */
export function formatCurrency(price: Any, currency: Currency | null | undefined): string {
    const amount = Number(price) || 0
    if (!currency) {
        return amount.toFixed(2)
    }
    const locale = localeTag()
    const symbol = currency.symbol ? currency.symbol : currency.code
    let formatter: Intl.NumberFormat
    try {
        formatter = new Intl.NumberFormat(locale, {
            style: 'currency',
            currency: currency.code,
            minimumFractionDigits: currency.decimal ?? 2,
            maximumFractionDigits: currency.decimal ?? 2,
        })
    } catch {
        formatter = new Intl.NumberFormat('en', { style: 'currency', currency: 'USD' })
    }
    if (!currency.currency_position) {
        if (!currency.symbol) {
            return formatter.format(amount)
        }
        return formatter
            .formatToParts(amount)
            .map((part) => (part.type === 'currency' ? currency.symbol : part.value))
            .join('')
    }
    const formatted = formatter
        .formatToParts(amount)
        .map((part) => {
            switch (part.type) {
                case 'currency':
                    return ''
                case 'group':
                    return currency.group_separator ? currency.group_separator : part.value
                case 'decimal':
                    return currency.decimal_separator ? currency.decimal_separator : part.value
                default:
                    return part.value
            }
        })
        .join('')
        .trim()
    switch (currency.currency_position) {
        case 'left':
            return symbol + formatted
        case 'left_with_space':
            return symbol + ' ' + formatted
        case 'right':
            return formatted + symbol
        case 'right_with_space':
            return formatted + ' ' + symbol
        default:
            return formatted
    }
}

/** PHP `date()` formats, the ones the panel uses. */
export function formatPhpDate(value: Any, format = 'Y-m-d H:i:s'): string {
    if (value === null || value === undefined || value === '') {
        return ''
    }
    const date = value instanceof Date ? value : new Date(typeof value === 'number' ? value * 1000 : String(value).replace(' ', 'T'))
    if (Number.isNaN(date.getTime())) {
        return String(value)
    }
    const pad = (n: number, w = 2) => String(n).padStart(w, '0')
    const months = [...Array(12).keys()].map((m) => new Date(2000, m, 1).toLocaleString('en', { month: 'long' }))
    const days = [...Array(7).keys()].map((d) => new Date(2000, 0, 2 + d).toLocaleString('en', { weekday: 'long' }))
    const map: Record<string, () => string> = {
        d: () => pad(date.getDate()),
        j: () => String(date.getDate()),
        D: () => days[date.getDay()].slice(0, 3),
        l: () => days[date.getDay()],
        N: () => String(date.getDay() || 7),
        m: () => pad(date.getMonth() + 1),
        n: () => String(date.getMonth() + 1),
        M: () => months[date.getMonth()].slice(0, 3),
        F: () => months[date.getMonth()],
        Y: () => String(date.getFullYear()),
        y: () => String(date.getFullYear()).slice(2),
        H: () => pad(date.getHours()),
        G: () => String(date.getHours()),
        h: () => pad(date.getHours() % 12 || 12),
        g: () => String(date.getHours() % 12 || 12),
        i: () => pad(date.getMinutes()),
        s: () => pad(date.getSeconds()),
        A: () => (date.getHours() < 12 ? 'AM' : 'PM'),
        a: () => (date.getHours() < 12 ? 'am' : 'pm'),
        U: () => String(Math.floor(date.getTime() / 1000)),
    }
    let out = ''
    for (let i = 0; i < format.length; i++) {
        const c = format[i]
        if (c === '\\' && i + 1 < format.length) {
            out += format[++i]
        } else {
            out += map[c] ? map[c]() : c
        }
    }
    return out
}

/** `core()`: the store's channels, locales, currencies and configuration. */
export const $core = {
    getConfigData(field: string): Any {
        const configs = core().configs
        if (!(field in configs) && panel().app.debug) {
            console.warn(`[admin] core().getConfigData('${field}') is not shared with the panel`)
        }
        return configs[field] ?? null
    },
    getAllChannels(): Dict[] {
        return core().channels
    },
    getCurrentChannel(): Dict | null {
        return core().current_channel
    },
    getCurrentChannelCode(): string | null {
        return core().current_channel?.code ?? null
    },
    getDefaultChannel(): Dict | null {
        return core().channels[0] ?? null
    },
    getRequestedChannel(): Dict | null {
        return core().requested_channel
    },
    getRequestedChannelCode(): string | null {
        return core().requested_channel?.code ?? null
    },
    getChannelName(channel: Dict | null | undefined): string {
        const found = core().channels.find((c) => c.id === channel?.id)
        return found?.name ?? channel?.name ?? ''
    },
    getAllLocales(): Dict[] {
        return core().locales
    },
    getCurrentLocale(): Dict | null {
        return core().current_locale
    },
    getRequestedLocale(): Dict | null {
        return core().requested_locale
    },
    getRequestedLocaleCode(key = 'locale'): string {
        return $str(panel().route.query[key] ?? core().requested_locale?.code ?? core().current_locale?.code ?? panel().ui.locale)
    },
    getDefaultLocaleCodeFromDefaultChannel(): string | null {
        return core().default_locale_code
    },
    getAllCurrencies(): Currency[] {
        return core().currencies
    },
    getBaseCurrency(): Currency | null {
        return core().base_currency
    },
    getBaseCurrencyCode(): string | null {
        return core().base_currency?.code ?? null
    },
    currencySymbol(code: Any): string {
        const value = typeof code === 'object' && code ? code.code : code
        const currency = core().currencies.find((c) => c.code === value)
        return currency?.symbol || value || ''
    },
    formatBasePrice(price: Any): string {
        return formatCurrency(price, core().base_currency)
    },
    formatPrice(price: Any, code?: string | null): string {
        const currency = core().currencies.find((c) => c.code === code) ?? core().base_currency
        return formatCurrency(price, currency ?? { id: 0, code: code ?? 'USD', name: code ?? 'USD' })
    },
    formatDate(date: Any, format = 'd-m-Y H:i:s'): string {
        return formatPhpDate(date, format)
    },
    getAdminEmailDetails(): { name: string; email: string } {
        return core().admin_email
    },
    getMaxUploadSize(): number {
        return core().max_upload_size
    },
    version(): string {
        return core().version
    },
    countries(): Dict[] {
        return core().view_data.countries ?? []
    },
    groupedStatesByCountries(): Dict {
        return core().view_data.groupedStatesByCountries ?? {}
    },
    getGuestCustomerGroup(): Dict | null {
        return core().view_data.getGuestCustomerGroup ?? null
    },
    countryName(code: string | null | undefined): string {
        const country = ($core.countries() as Dict[]).find((c) => c.code === code)
        return country?.name ?? code ?? ''
    },
    isCountryRequired(): boolean {
        return $truthy(core().configs['customer.address.requirements.country'])
    },
    isStateRequired(): boolean {
        return $truthy(core().configs['customer.address.requirements.state'])
    },
    isPostCodeRequired(): boolean {
        return $truthy(core().configs['customer.address.requirements.postcode'])
    },
}

/** `config($key)` for the few application settings screens read. */
export function $config(key: string, fallback: Any = null): Any {
    const app = panel().app
    switch (key) {
        case 'app.name':
            return app.name
        case 'app.url':
            return app.url
        case 'app.admin_url':
            return app.admin_url
        case 'app.locale':
            return panel().ui.locale
        case 'app.fallback_locale':
            return boot.fallback_locale
        default:
            return app.config?.[key] ?? fallback
    }
}

export function $locale(): string {
    return panel().ui.locale
}

/* -------------------------------------------------------------------------------------------- */
/* Assets and storage                                                                            */
/* -------------------------------------------------------------------------------------------- */

const IMAGES = import.meta.glob('../../themes/admin/assets/images/**/*', {
    eager: true,
    query: '?url',
    import: 'default',
}) as Record<string, string>

const ASSETS: Record<string, string> = Object.fromEntries(
    Object.entries(IMAGES).map(([path, url]) => [path.replace('../../themes/admin/assets/', ''), url]),
)

/** `bagisto_asset($path)`: the built URL of one of the panel's own images. */
export function $asset(path: string, namespace?: string): string {
    const key = String(path).replace(/^\//, '')
    if (namespace === 'shop') {
        return panel().ui.shop_assets?.[key] ?? ''
    }
    return ASSETS[key] ?? ''
}

/** `Storage::url($path)` on the public disk. */
export function $storageUrl(path: Any): string {
    const value = $str(path)
    if (/^https?:\/\//.test(value)) {
        return value
    }
    const base = panel().core.storage_url || $url('storage/')
    return base.replace(/\/?$/, '/') + value.replace(/^\//, '')
}

/** The Magic AI models of the enabled providers, for `text` or `image` generation. */
export function $aiModelsForProviders(_providers: Any, kind: 'text' | 'image'): Dict[] {
    return panel().core.ai_models?.[kind] ?? []
}

/** The image cache's URL of an image (`image_url($path, $template)`). */
export function $imageUrl(path: Any, template = 'original'): string {
    return $url(`cache/${template}/${$str(path)}`)
}

/* -------------------------------------------------------------------------------------------- */
/* Jinja and PHP semantics                                                                      */
/* -------------------------------------------------------------------------------------------- */

/**
 * The rules an attribute's `validations` give vee-validate. The server writes them as the object
 * literal Blade printed into `:rules` (`{ required: true, size:2048, mimes: ["image/png"], regex:
 * /^\d+$/ }`), the regex last and unquoted; this reads that literal without evaluating it. Any
 * other value (an object, a `required|email` string) is returned as it is.
 */
export function $rules(value: Any): Any {
    if (typeof value !== 'string') {
        return value
    }
    const source = value.trim()
    if (!source.startsWith('{') || !source.endsWith('}')) {
        return value
    }
    let body = source.slice(1, -1).trim()
    const rules: Record<string, Any> = {}
    const regex = /(?:^|,\s*)regex:\s*/.exec(body)
    if (regex) {
        const pattern = body.slice(regex.index + regex[0].length).trim()
        const literal = /^\/([\s\S]*)\/([a-z]*)$/.exec(pattern)
        try {
            rules.regex = literal ? new RegExp(literal[1], literal[2]) : new RegExp(pattern)
        } catch {
            rules.regex = pattern
        }
        body = body.slice(0, regex.index)
    }
    body = body.replace(/(?:^|,\s*)mimes:\s*(\[[^\]]*\])/, (_, list: string) => {
        try {
            rules.mimes = JSON.parse(list)
        } catch {
            rules.mimes = []
        }
        return ''
    })
    for (const part of body.split(',')) {
        const at = part.indexOf(':')
        if (at < 0) {
            continue
        }
        const key = part.slice(0, at).trim()
        const raw = part.slice(at + 1).trim()
        if (!key) {
            continue
        }
        rules[key] = raw === 'true' ? true : raw === 'false' ? false : raw !== '' && !Number.isNaN(Number(raw)) ? Number(raw) : raw.replace(/^['"]|['"]$/g, '')
    }
    return rules
}

/** PHP's truthiness, which the ported templates' conditions keep: `null`, `false`, `0`, `""`,
 * `"0"`, `[]` and `{}` are false. */
export function $truthy(value: Any): boolean {
    if (value === null || value === undefined || value === false || value === 0 || value === '' || value === '0') {
        return false
    }
    if (Array.isArray(value)) {
        return value.length > 0
    }
    if (typeof value === 'object') {
        if (value instanceof Date) {
            return true
        }
        return Object.keys(value).length > 0
    }
    if (typeof value === 'number') {
        return !Number.isNaN(value)
    }
    return true
}

/** A value as Jinja prints it. */
export function $str(value: Any): string {
    if (value === null || value === undefined) {
        return ''
    }
    if (typeof value === 'string') {
        return value
    }
    if (typeof value === 'boolean') {
        return value ? 'true' : 'false'
    }
    if (typeof value === 'number') {
        return String(value)
    }
    if (Array.isArray(value) || typeof value === 'object') {
        return JSON.stringify(value)
    }
    return String(value)
}

/** Jinja's `~`. */
export function $cat(...parts: Any[]): string {
    return parts.map($str).join('')
}

/** Jinja's `a or b`: `a` when it is true, `b` otherwise. Also `|if_null` and `|default`. */
export function $or(value: Any, fallback: Any): Any {
    return $truthy(value) ? value : fallback
}

export function $default(value: Any, fallback: Any = ''): Any {
    return value === undefined || value === null ? fallback : value
}

export function $len(value: Any): number {
    if (value === null || value === undefined) {
        return 0
    }
    if (typeof value === 'string' || Array.isArray(value)) {
        return value.length
    }
    if (typeof value === 'object') {
        return Object.keys(value).length
    }
    return 0
}

/** `|php_values`: a list's items or a map's values. */
export function $values(value: Any): Any[] {
    if (value === null || value === undefined) {
        return []
    }
    if (Array.isArray(value)) {
        return value
    }
    if (typeof value === 'object') {
        return Object.values(value)
    }
    return [value]
}

/** `|items`: `[key, value]` pairs of a map, or `[index, item]` of a list. */
export function $entries(value: Any): Array<[Any, Any]> {
    if (value === null || value === undefined) {
        return []
    }
    if (Array.isArray(value)) {
        return value.map((item, index) => [index, item])
    }
    if (typeof value === 'object') {
        return Object.entries(value)
    }
    return []
}

/** What `{% for x in value %}` iterates: a list's items, a map's keys, a string's characters. */
export function $iter(value: Any): Any[] {
    if (value === null || value === undefined || value === false) {
        return []
    }
    if (Array.isArray(value)) {
        return value
    }
    if (typeof value === 'string') {
        return [...value]
    }
    if (typeof value === 'object') {
        return Object.keys(value)
    }
    return []
}

export function $list(value: Any): Any[] {
    return $values(value)
}

export function $keys(value: Any): string[] {
    return value && typeof value === 'object' ? Object.keys(value) : []
}

/** Jinja's `in`. */
export function $in(needle: Any, haystack: Any): boolean {
    if (haystack === null || haystack === undefined) {
        return false
    }
    if (typeof haystack === 'string') {
        return haystack.includes($str(needle))
    }
    if (Array.isArray(haystack)) {
        // eslint-disable-next-line eqeqeq
        return haystack.some((item) => item == needle)
    }
    if (typeof haystack === 'object') {
        return Object.prototype.hasOwnProperty.call(haystack, needle)
    }
    return false
}

export const $includes = (haystack: Any, needle: Any) => $in(needle, haystack)

export function $int(value: Any): number {
    if (typeof value === 'boolean') {
        return value ? 1 : 0
    }
    const number = parseInt($str(value), 10)
    return Number.isNaN(number) ? 0 : number
}

export function $float(value: Any): number {
    const number = parseFloat($str(value))
    return Number.isNaN(number) ? 0 : number
}

/** `|php_number`: a numeric string as a number. */
export function $number(value: Any): number {
    const number = Number(value)
    return Number.isNaN(number) ? 0 : number
}

export function $round(value: Any, precision = 0): number {
    const factor = 10 ** precision
    return Math.round(Number(value) * factor) / factor
}

/** `number_format($value, $decimals, $point, $separator)`. */
export function $numberFormat(value: Any, decimals = 0, point = '.', separator = ','): string {
    const fixed = (Number(value) || 0).toFixed(decimals)
    const [whole, fraction] = fixed.split('.')
    const grouped = whole.replace(/\B(?=(\d{3})+(?!\d))/g, separator)
    return fraction ? `${grouped}${point}${fraction}` : grouped
}

/** `data_get($target, $key, $default)` with dot notation. */
export function $get(target: Any, key: Any, fallback: Any = null): Any {
    if (key === null || key === undefined) {
        return target
    }
    let value = target
    for (const segment of String(key).split('.')) {
        if (value === null || value === undefined || typeof value !== 'object') {
            return fallback
        }
        value = value[segment]
    }
    return value === undefined ? fallback : value
}

export function $slice(value: Any, start?: number, stop?: number): Any {
    if (typeof value === 'string' || Array.isArray(value)) {
        return value.slice(start ?? 0, stop ?? undefined)
    }
    return $values(value).slice(start ?? 0, stop ?? undefined)
}

export function $first(value: Any): Any {
    if (typeof value === 'string') {
        return value.charAt(0)
    }
    return $values(value)[0] ?? null
}

export function $last(value: Any): Any {
    const values = typeof value === 'string' ? [...value] : $values(value)
    return values[values.length - 1] ?? null
}

/** Jinja's `range(stop)` and `range(start, stop, step)`. */
export function $range(start: number, stop?: number, step = 1): number[] {
    if (stop === undefined) {
        stop = start
        start = 0
    }
    const out: number[] = []
    for (let i = Number(start); step > 0 ? i < Number(stop) : i > Number(stop); i += step) {
        out.push(i)
    }
    return out
}

export function $basename(value: Any): string {
    return $str(value).split(/[\\/]/).pop() ?? ''
}

export const $upper = (value: Any) => $str(value).toUpperCase()
export const $lower = (value: Any) => $str(value).toLowerCase()
export const $trim = (value: Any) => $str(value).trim()
export const $capitalize = (value: Any) => ucfirst($str(value).toLowerCase())
export const $ucwords = (value: Any) => $str(value).replace(/(^|\s)(\S)/g, (_m, s: string, c: string) => s + c.toUpperCase())
export const $title = (value: Any) => $str(value).toLowerCase().replace(/(^|\s|-)(\S)/g, (_m, s: string, c: string) => s + c.toUpperCase())
export const $striptags = (value: Any) => $str(value).replace(/<[^>]*>/g, '')
export const $slug = (value: Any) => $str(value).toLowerCase().replace(/[^\w\s-]/g, '').replace(/[\s_-]+/g, '-').replace(/^-+|-+$/g, '')
export const $kebab = (value: Any) => $str(value).replace(/([a-z])([A-Z])/g, '$1-$2').replace(/[\s_]+/g, '-').toLowerCase()
export const $snake = (value: Any) => $str(value).replace(/([a-z])([A-Z])/g, '$1_$2').replace(/[\s-]+/g, '_').toLowerCase()
export const $camel = (value: Any) => $str(value).replace(/[-_\s]+(.)?/g, (_m, c?: string) => (c ? c.toUpperCase() : ''))
export const $studly = (value: Any) => ucfirst($camel(value))
export const $limit = (value: Any, limit = 100, end = '...') => ($str(value).length > limit ? $str(value).slice(0, limit) + end : $str(value))

export function $replace(value: Any, from: Any, to: Any = ''): string {
    if (from && typeof from === 'object' && !Array.isArray(from)) {
        let out = $str(value)
        for (const [k, v] of Object.entries(from)) {
            out = out.split(k).join($str(v))
        }
        return out
    }
    return $str(value).split($str(from)).join($str(to))
}

export function $split(value: Any, separator: Any = ' '): string[] {
    const text = $str(value)
    return text === '' ? [] : text.split($str(separator))
}

export function $join(value: Any, separator = ''): string {
    return $values(value).map($str).join(separator)
}

/** Jinja's `+`, which joins two lists. */
export function $add(a: Any, b: Any): Any {
    return Array.isArray(a) && Array.isArray(b) ? [...a, ...b] : a + b
}

/** Jinja's `sort`: by the items, or by `attribute` (a dotted path); case-insensitive unless asked. */
export function $sort(
    value: Any,
    options: { attribute?: string; reverse?: boolean; case_sensitive?: boolean } = {},
): Any[] {
    const key = (item: Any): Any => {
        const picked = options.attribute ? $get(item, options.attribute) : item
        return typeof picked === 'string' && !options.case_sensitive ? picked.toLowerCase() : picked
    }
    const sorted = [...$values(value)].sort((a, b) => {
        const x = key(a)
        const y = key(b)
        return x > y ? 1 : x < y ? -1 : 0
    })
    return options.reverse ? sorted.reverse() : sorted
}

export function $reverse(value: Any): Any {
    return typeof value === 'string' ? [...value].reverse().join('') : [...$values(value)].reverse()
}

export function $unique(value: Any): Any[] {
    return [...new Set($values(value))]
}

export function $sum(value: Any, options?: { attribute?: string }): number {
    return $values(value).reduce((total: number, item: Any) => total + Number(options?.attribute ? $get(item, options.attribute) : item) || 0, 0)
}

export const $minOf = (value: Any) => Math.min(...$values(value).map(Number))
export const $maxOf = (value: Any) => Math.max(...$values(value).map(Number))
export const $max = (...values: Any[]) => Math.max(...values.flatMap((v) => (Array.isArray(v) ? v : [v])).map(Number))
export const $min = (...values: Any[]) => Math.min(...values.flatMap((v) => (Array.isArray(v) ? v : [v])).map(Number))

/** Jinja's `map(attribute=..)` and `map('filter')`. */
export function $map(value: Any, options: Any): Any[] {
    const items = $values(value)
    if (options && typeof options === 'object' && 'attribute' in options) {
        return items.map((item) => $get(item, options.attribute, options.default ?? null))
    }
    if (typeof options === 'string') {
        const filter = ($f as Dict)[options] ?? (globalThis as Dict)['$' + options]
        return typeof filter === 'function' ? items.map((item) => filter(item)) : items
    }
    return items
}

function test(name: string | undefined, value: Any, argument?: Any): boolean {
    switch (name) {
        case undefined:
            return $truthy(value)
        case 'equalto':
        case 'eq':
        case '==':
            // eslint-disable-next-line eqeqeq
            return value == argument
        case 'ne':
        case '!=':
            // eslint-disable-next-line eqeqeq
            return value != argument
        case 'none':
            return value === null || value === undefined
        case 'defined':
            return value !== undefined
        case 'in':
            return $in(value, argument)
        default:
            return $truthy(value)
    }
}

export function $select(value: Any, name?: string, argument?: Any): Any[] {
    return $values(value).filter((item) => test(name, item, argument))
}

export function $reject(value: Any, name?: string, argument?: Any): Any[] {
    return $values(value).filter((item) => !test(name, item, argument))
}

export function $selectattr(value: Any, attribute: string, name?: string, argument?: Any): Any[] {
    return $values(value).filter((item) => test(name, $get(item, attribute), argument))
}

export function $rejectattr(value: Any, attribute: string, name?: string, argument?: Any): Any[] {
    return $values(value).filter((item) => !test(name, $get(item, attribute), argument))
}

export function $pluck(value: Any, attribute: string): Any[] {
    return $values(value).map((item) => $get(item, attribute))
}

export function $merge(...values: Any[]): Any {
    if (values.every(Array.isArray)) {
        return values.flat()
    }
    return Object.assign({}, ...values.map((v) => v ?? {}))
}

export function $batch(value: Any, size: number): Any[][] {
    const items = $values(value)
    const out: Any[][] = []
    for (let i = 0; i < items.length; i += size) {
        out.push(items.slice(i, i + size))
    }
    return out
}

/** PHP's `urlencode`. */
export function phpUrlencode(value: Any): string {
    return encodeURIComponent($str(value)).replace(/[!'()*~]/g, (c) => '%' + c.charCodeAt(0).toString(16).toUpperCase()).replace(/%20/g, '+')
}

/** `http_build_query($data)`. */
/**
 * The attributes a Blade view printed inside a tag (`{{ 'selected' if x }}`), as an object for
 * `v-bind`: `selected`, `checked disabled`, `data-id="4"`; an object is taken as it is.
 */
/** `Arr::toCssClasses` (`@class`): numeric keys always, string keys when their value is truthy. */
export function $classList(classes: Any): string {
    if (!classes || typeof classes !== 'object') {
        return $str(classes)
    }
    return Object.entries(classes as Dict)
        .filter(([key, value]) => (/^\d+$/.test(key) ? true : $truthy(value)))
        .map(([key, value]) => (/^\d+$/.test(key) ? $str(value) : key))
        .join(' ')
}

/** A Blade component's attribute bag: the attributes, with `merge` adding classes to them. */
export function $attributes(attrs: Any): Dict & { merge(extra: Dict): Dict } {
    const base: Dict = attrs && typeof attrs === 'object' ? { ...(attrs as Dict) } : {}
    return Object.assign(base, {
        merge(extra: Dict): Dict {
            const out: Dict = { ...extra, ...base }
            delete out.merge
            if (extra.class || base.class) {
                out.class = [$str(extra.class), $str(base.class)].filter(Boolean).join(' ')
            }
            return out
        },
    })
}

export function $attrString(value: Any): Dict {
    if (value && typeof value === 'object') {
        return value as Dict
    }
    const out: Dict = {}
    const text = $str(value)
    const re = /([^\s=]+)(?:\s*=\s*(?:"([^"]*)"|'([^']*)'|(\S+)))?/g
    let m: RegExpExecArray | null
    while ((m = re.exec(text))) {
        out[m[1]!] = m[2] ?? m[3] ?? m[4] ?? ''
    }
    return out
}

export function $httpBuildQuery(data: Any): string {
    const parts: string[] = []
    const add = (prefix: string, value: Any) => {
        if (value === null || value === undefined) {
            return
        }
        if (typeof value === 'object') {
            for (const [k, v] of Object.entries(value)) {
                add(prefix ? `${prefix}[${k}]` : k, v)
            }
        } else {
            parts.push(`${phpUrlencode(prefix)}=${phpUrlencode(typeof value === 'boolean' ? (value ? 1 : 0) : value)}`)
        }
    }
    add('', data)
    return parts.join('&')
}

export function $format(format: Any, ...args: Any[]): string {
    let index = 0
    return $str(format).replace(/%[sd]/g, () => $str(args[index++]))
}

export function $after(value: Any, search: string): string {
    const text = $str(value)
    const at = text.indexOf(search)
    return at < 0 ? text : text.slice(at + search.length)
}

export function $before(value: Any, search: string): string {
    const text = $str(value)
    const at = text.indexOf(search)
    return at < 0 ? text : text.slice(0, at)
}

export const $startsWith = (value: Any, prefix: Any) => $str(value).startsWith($str(prefix))
export const $endsWith = (value: Any, suffix: Any) => $str(value).endsWith($str(suffix))
export const $plural = (value: Any) => $str(value) + 's'
export const $words = (value: Any, words = 100, end = '...') => {
    const list = $str(value).split(/\s+/)
    return list.length > words ? list.slice(0, words).join(' ') + end : $str(value)
}

/** `date($format, $timestamp)` and `Carbon::parse($value)->format(..)`. */
export function $date(value: Any, format?: string): string {
    if (format === undefined && typeof value === 'string' && !/\d{4}-\d{2}-\d{2}/.test(value)) {
        return formatPhpDate(new Date(), value)
    }
    return formatPhpDate(value ?? new Date(), format ?? 'Y-m-d H:i:s')
}

export const $dateFormat = (value: Any, format: string) => formatPhpDate(value, format)

export function $now(): Date {
    return new Date()
}

export function $rand(min = 0, max = 2147483647): number {
    return Math.floor(Math.random() * (max - min + 1)) + min
}

/** A translatable model as the views read it: its attributes, and `translate($locale)`. */
export function $translatable(model: Any): Any {
    if (!model || typeof model !== 'object') {
        return model
    }
    const translations: Dict[] = Array.isArray(model.translations) ? model.translations : []
    return {
        ...model,
        translate(locale: string): Dict | null {
            return translations.find((translation) => translation.locale === locale) ?? null
        },
    }
}

/** `lang_get($key)`: a translation group as a value. */
export function $langGet(key: string): Any {
    return lookup(key) ?? null
}

/** The filters with no helper of their own. */
export const $f = {
    wordwrap(value: Any, width = 75, breakWith = '\n', cut = false): string {
        const words = $str(value).split(' ')
        const lines: string[] = []
        let line = ''
        for (let word of words) {
            while (cut && word.length > width) {
                if (line) {
                    lines.push(line)
                    line = ''
                }
                lines.push(word.slice(0, width))
                word = word.slice(width)
            }
            if (line && (line + ' ' + word).length > width) {
                lines.push(line)
                line = word
            } else {
                line = line ? line + ' ' + word : word
            }
        }
        if (line) {
            lines.push(line)
        }
        return lines.join(breakWith)
    },
    nl2br(value: Any): string {
        return $str(value)
    },
    truncate(value: Any, length = 255, _killwords = false, end = '...'): string {
        return $limit(value, length, end)
    },
}

/** Jinja's tests, for the few `is` tests left as calls. */
export const $is = {
    defined: (value: Any) => value !== undefined,
    none: (value: Any) => value === null || value === undefined,
    string: (value: Any) => typeof value === 'string',
    number: (value: Any) => typeof value === 'number',
    mapping: (value: Any) => value !== null && typeof value === 'object' && !Array.isArray(value),
    sequence: (value: Any) => Array.isArray(value) || typeof value === 'string',
    iterable: (value: Any) => Array.isArray(value) || (value !== null && typeof value === 'object'),
    odd: (value: Any) => Number(value) % 2 === 1,
    even: (value: Any) => Number(value) % 2 === 0,
    true: (value: Any) => value === true,
    false: (value: Any) => value === false,
}

export function $isMapping(value: Any): boolean {
    return $is.mapping(value)
}

/* -------------------------------------------------------------------------------------------- */
/* Partials included by name                                                                     */
/* -------------------------------------------------------------------------------------------- */

const PARTIALS = import.meta.glob('./screens/**/Partial.vue') as Record<string, () => Promise<{ default: Component }>>

function partialPath(view: string): string {
    return './screens/' + view.replace(/^admin[.:]+/, '').split('.').join('/') + '/Partial.vue'
}

/* -------------------------------------------------------------------------------------------- */
/* The configuration tree                                                                        */
/* -------------------------------------------------------------------------------------------- */

const FIELD_PROPERTIES = [
    'item_key', 'name', 'title', 'info', 'type', 'path', 'validation', 'depends', 'default',
    'channel_based', 'locale_based', 'placeholder', 'options', 'is_visible',
] as const

/** `Webkul\Core\SystemConfig\ItemField`, from the props the configuration screen gets. */
class ConfigField {
    constructor(private readonly data: Dict) {}
    getName(): string { return $str(this.data.name) }
    getTitle(): string { return $str(this.data.title) }
    getInfo(): string { return $str(this.data.info) }
    getType(): string { return $str(this.data.type) }
    getPath(): string | null { return (this.data.path as string | null) ?? null }
    getItemKey(): string { return $str(this.data.item_key) }
    getValidations(): string { return $str(this.data.validations) }
    getDepends(): Any { return this.data.depends ?? null }
    getDefault(): Any { return this.data.default ?? null }
    getChannelBased(): boolean { return Boolean(this.data.channel_based) }
    getLocaleBased(): boolean { return Boolean(this.data.locale_based) }
    getNameKey(): string { return $str(this.data.name_key) }
    isRequired(): string { return $str(this.data.is_required) }
    getPlaceholder(): Any { return this.data.placeholder ?? null }
    getOptions(): Any { return this.data.options ?? [] }
    getDependFieldName(): string { return $str(this.data.depend_field_name) }
    getDependFieldValue(): string { return $str(this.data.depend_field_value) }
    /** `getNameField($key)`: the key, `a.b.c`, as the form field name `a[b][c]`. */
    getNameField(key?: string | null): string {
        if (!key) {
            return $str(this.data.name_field)
        }
        const [first, ...rest] = key.split('.')
        return first + rest.map((part) => `[${part}]`).join('')
    }
    /** `json_encode($field)`: its public properties. */
    toJSON(): Dict {
        return Object.fromEntries(FIELD_PROPERTIES.map((key) => [key, this.data[key] ?? null]))
    }
}

/** `Webkul\Core\SystemConfig\Item`, from the props the configuration screens get. */
class ConfigItem {
    readonly children: Record<string, ConfigItem>
    constructor(private readonly data: Dict) {
        this.children = Object.fromEntries(
            ((data.children as Dict[] | undefined) ?? []).map((child) => [$str(child.slot), new ConfigItem(child)]),
        )
    }
    getName(): string { return $str(this.data.name) }
    getInfo(): string { return $str(this.data.info) }
    getKey(): string { return $str(this.data.key) }
    getIcon(): string | null { return (this.data.icon as string | null) ?? null }
    getIconClass(): string | null { return (this.data.icon_class as string | null) ?? null }
    getRoute(): string | null { return (this.data.route as string | null) ?? null }
    haveChildren(): boolean { return Object.keys(this.children).length > 0 }
    /** Its children by the key the parent holds them under, in their `sort` order. */
    getChildren(): Record<string, ConfigItem> { return this.children }
    getFields(): ConfigField[] {
        return ((this.data.fields as Dict[] | undefined) ?? []).map((field) => new ConfigField(field))
    }
    private shows(element: string): boolean {
        return Boolean((this.data.shows as Dict | undefined)?.[element] ?? true)
    }
    showsTitleSection(): boolean { return this.shows('title_section') }
    showsSaveButton(): boolean { return this.shows('save_button') }
    showsChannelSwitcher(): boolean { return this.shows('channel_switcher') }
    showsLocaleSwitcher(): boolean { return this.shows('locale_switcher') }
    /** `json_encode($item)`: its public properties. */
    toJSON(): Dict {
        const { slot: _slot, shows: _shows, children: _children, fields, ...properties } = this.data
        return { ...properties, children: Object.keys(this.children).length ? this.children : [], fields: fields ?? null }
    }
}

const configCache = new WeakMap<object, { items: ConfigItem[]; active: ConfigItem | null }>()

/**
 * `system_config()`, as the configuration screens call it: the tree the server sends in their
 * `systemConfig` prop (`items` on the index, `active` and its fields' stored `values` on a
 * group's page).
 */
export function $systemConfig() {
    const data = ($props().systemConfig as Dict | undefined) ?? {}
    let tree = configCache.get(data)
    if (!tree) {
        tree = {
            items: ((data.items as Dict[] | undefined) ?? []).map((item) => new ConfigItem(item)),
            active: data.active ? new ConfigItem(data.active as Dict) : null,
        }
        configCache.set(data, tree)
    }
    const values = (data.values as Dict | undefined) ?? {}
    const { items, active } = tree
    return {
        getItems: (): ConfigItem[] => items,
        getActiveConfigurationItem: (): ConfigItem | null => active,
        /** The stored value of a field of the page's group, in the channel and locale the page
         * was requested for (the server reads it for them). */
        getConfigData: (field: string, _channel?: string | null, _locale?: string | null): Any =>
            values[field] ?? null,
    }
}

/** Whether a partial view was ported (`view()->exists($view)`). */
export function $viewExists(view: Any): boolean {
    return partialPath($str(view)) in PARTIALS
}

const includeCache = new Map<string, Component>()

/** A partial ported from a view included by a computed name (`@include($view)`). */
export function $include(view: Any): Component {
    const name = $str(view)
    const cached = includeCache.get(name)
    if (cached) {
        return cached
    }
    const loader = PARTIALS[partialPath(name)]
    const component = loader
        ? defineAsyncComponent(loader)
        : { name: 'MissingPartial', render: () => h('div', { 'data-missing-partial': name }) }
    includeCache.set(name, component)
    return component
}

/* -------------------------------------------------------------------------------------------- */
/* Services: HTTP, events                                                                        */
/* -------------------------------------------------------------------------------------------- */

axios.defaults.headers.common['X-Requested-With'] = 'XMLHttpRequest'
axios.interceptors.request.use((config) => {
    const token = $csrf()
    if (token) {
        config.headers.set('X-CSRF-TOKEN', token)
    }
    return config
})

/** The panel's HTTP client: same-origin requests with the session's CSRF token. */
export const $axios = axios

/** The panel's event bus (`$emitter`), which flash messages and confirmations listen on. */
export const $emitter = mitt<Record<string, Any>>()

declare global {
    // Bagisto's scripts reach these as globals (`axios.get(...)`), as well as through `window`.
    var axios: typeof import('axios').default
    var emitter: typeof $emitter
}

window.axios = axios
window.emitter = $emitter

/* -------------------------------------------------------------------------------------------- */
/* Plugin                                                                                        */
/* -------------------------------------------------------------------------------------------- */

const GLOBALS = {
    $t, $tHtml, $tc, $lines, $route, $routeIs, $currentRoute, $request, $requestQuery, $requestInput, $requestHas,
    $urlCurrent, $urlFull, $urlPrevious, $url, $can, $bouncer, $authUser, $authCheck, $csrf, $old, $errors,
    $core, $config, $locale, $asset, $storageUrl, $imageUrl, $rules, $truthy, $str, $cat, $or, $default, $len,
    $values, $entries, $iter, $list, $keys, $in, $includes, $int, $float, $number, $round, $numberFormat,
    $get, $slice, $first, $last, $range, $basename, $upper, $lower, $trim, $capitalize, $ucwords, $title,
    $striptags, $slug, $kebab, $snake, $camel, $studly, $limit, $replace, $split, $join, $sort, $reverse,
    $add, $unique, $sum, $minOf, $maxOf, $max, $min, $map, $select, $reject, $selectattr, $rejectattr, $pluck,
    $merge, $batch, $httpBuildQuery, $attrString, $classList, $attributes, $error, $format, $after, $before, $startsWith, $endsWith, $plural, $words,
    $date, $dateFormat, $now, $rand, $translatable, $langGet, $f, $is, $isMapping, $viewExists, $include, $systemConfig,
    $axios, $emitter, $aiModelsForProviders,
}

export type RuntimeGlobals = typeof GLOBALS

declare module 'vue' {
    // eslint-disable-next-line @typescript-eslint/no-empty-object-type
    interface ComponentCustomProperties extends RuntimeGlobals {
        $admin: { formatPrice(price: Any): string }
        /** The screens call methods of the components they hold by ref (`$refs.modal.open()`). */
        $refs: Record<string, Any>
    }
}

declare module '@inertiajs/core' {
    interface InertiaConfig {
        /** Every page carries the panel; the rest are the screen's own props, named by its view. */
        sharedPageProps: { panel: PanelProps; [prop: string]: Any }
    }
}

/** Installs the runtime's helpers as global properties, for templates. */
export const RuntimePlugin = {
    install(app: App): void {
        Object.assign(app.config.globalProperties, GLOBALS)
        app.config.globalProperties.$admin = {
            formatPrice: (price: Any) => $core.formatBasePrice(price),
        }
    },
}
