<!--
    A declarative section: the title, status, fields, links and actions a Rust plugin described,
    drawn with the shared controls. Everything the plugin sent is shown as text; actions are sent
    with the panel's CSRF token, after the plugin's confirmation question when it asked one.
-->
<script setup lang="ts">
import { router } from '@inertiajs/vue3'
import { ref } from 'vue'

import { $csrf, $emitter, $locale } from '@admin/runtime'
import Badge from '../components/ui/Badge.vue'
import Button from '../components/ui/Button.vue'
import { CARD_CLASS, CARD_TITLE_CLASS } from '../components/ui/variants'
import type { Panel, PanelAction, PanelField } from './types'

const props = defineProps<{ id: string; panel: Panel }>()

const busy = ref<number | null>(null)

/** `url` when it is an http(s) or same-site URL; anything else (`javascript:`, `data:`) is dropped. */
function safeUrl(url: string): string | undefined {
    try {
        const parsed = new URL(url, window.location.href)
        return parsed.protocol === 'http:' || parsed.protocol === 'https:' ? parsed.href : undefined
    } catch {
        return undefined
    }
}

/** A money or date field's text in the admin's locale; the value as sent when it can't be read. */
function formatted(field: PanelField): string {
    try {
        if (field.type === 'money') {
            return new Intl.NumberFormat($locale(), { style: 'currency', currency: field.currency }).format(field.amount)
        }
        if (field.type === 'date') {
            const date = new Date(field.value)
            const timed = field.value.includes('T')
            return Number.isNaN(date.getTime())
                ? field.value
                : new Intl.DateTimeFormat($locale(), timed ? { dateStyle: 'medium', timeStyle: 'short' } : { dateStyle: 'medium' }).format(date)
        }
    } catch {
        // An unknown currency or locale: fall through to the raw value.
    }
    return field.type === 'money' ? `${field.amount} ${field.currency}` : 'value' in field ? field.value : ''
}

function send(action: PanelAction, index: number): void {
    const go = () => {
        const url = safeUrl(action.url)
        if (!url) {
            console.error(`[rusty-register] Section "${props.id}" action "${action.id}" has an unsafe URL.`)
            return
        }
        busy.value = index
        router.visit(url, {
            method: action.method,
            data: { _token: $csrf() },
            preserveScroll: true,
            onFinish: () => (busy.value = null),
        })
    }
    if (action.confirm) {
        $emitter.emit('open-confirm-modal', { message: action.confirm, agree: go })
    } else {
        go()
    }
}
</script>

<template>
    <section :class="CARD_CLASS" :data-section="props.id" :aria-labelledby="`section-${props.id}-title`">
        <div class="mb-4 flex items-start justify-between gap-2.5">
            <div>
                <h2 :id="`section-${props.id}-title`" :class="[CARD_TITLE_CLASS, 'mb-0!']">{{ panel.title }}</h2>
                <p v-if="panel.description" class="mt-1 text-sm text-gray-600 dark:text-gray-300">{{ panel.description }}</p>
            </div>
            <Badge v-if="panel.status" :tone="panel.status.tone">{{ panel.status.label }}</Badge>
        </div>

        <dl v-if="panel.fields.length" class="grid gap-x-4 gap-y-2 sm:grid-cols-[max-content_1fr]">
            <template v-for="(field, index) in panel.fields" :key="index">
                <dt class="text-sm text-gray-600 dark:text-gray-300">{{ field.label }}</dt>
                <dd class="text-sm font-semibold text-gray-800 dark:text-white">
                    <Badge v-if="field.type === 'badge'" :tone="field.tone">{{ field.value }}</Badge>
                    <a v-else-if="field.type === 'link'" :href="safeUrl(field.url)" class="text-link hover:underline" rel="noopener">{{ field.value }}</a>
                    <time v-else-if="field.type === 'date'" :datetime="field.value">{{ formatted(field) }}</time>
                    <template v-else>{{ formatted(field) }}</template>
                </dd>
            </template>
        </dl>

        <ul v-if="panel.links.length" class="mt-4 flex flex-wrap gap-x-4 gap-y-1">
            <li v-for="(link, index) in panel.links" :key="index">
                <a :href="safeUrl(link.url)" class="text-sm font-semibold text-link hover:underline" rel="noopener">{{ link.label }}</a>
            </li>
        </ul>

        <div v-if="panel.actions.length" class="mt-4 flex flex-wrap gap-2.5">
            <Button
                v-for="(action, index) in panel.actions"
                :key="action.id"
                :variant="action.tone === 'danger' ? 'danger' : index === 0 ? 'primary' : 'secondary'"
                :data-action="action.id"
                :loading="busy === index"
                :disabled="busy !== null && busy !== index"
                @click="send(action, index)"
            >
                {{ action.label }}
            </Button>
        </div>
    </section>
</template>
