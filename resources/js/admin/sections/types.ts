/**
 * The sections the server resolved for a mount point, as `admin_ui::sections::Resolved` serializes
 * them. The shapes mirror `src/admin_ui/sections.rs`.
 */
import type { Tone } from '../components/ui/variants'

export type { Tone }

export type FieldValue =
    | { type: 'text'; value: string }
    /** An amount in an ISO 4217 currency, formatted in the admin's locale. */
    | { type: 'money'; amount: number; currency: string }
    /** An ISO 8601 date or date-time, formatted in the admin's locale. */
    | { type: 'date'; value: string }
    | { type: 'badge'; value: string; tone: Tone }
    | { type: 'link'; value: string; url: string }

export type PanelField = { label: string } & FieldValue

export type PanelLink = { label: string; url: string }

export type PanelAction = {
    id: string
    label: string
    url: string
    method: 'post' | 'put' | 'delete'
    confirm?: string | null
    tone: Tone
}

export type Panel = {
    title: string
    description?: string | null
    status?: { label: string; tone: Tone } | null
    fields: PanelField[]
    links: PanelLink[]
    actions: PanelAction[]
}

export type ResolvedSection =
    | { id: string; mount: string; kind: 'panel'; panel: Panel }
    | { id: string; mount: string; kind: 'component'; component: string; props: Record<string, unknown> }

/**
 * What a section component receives: its typed `props` from the server, plus where it is shown.
 * Declare yours as `defineProps<SectionProps<{ notes: string[] }>>()`.
 */
export type SectionProps<P extends Record<string, unknown> = Record<string, unknown>> = {
    sectionId: string
    mount: string
    props: P
}
