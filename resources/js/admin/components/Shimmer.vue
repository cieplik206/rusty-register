<!--
    `admin::shimmer.*`: the placeholder a part of a page shows while its data loads. `name` is the
    Blade component's name below `admin::shimmer.` (`datagrid.table.head`); props it is not given
    take the defaults the Blade component declared.
-->
<script setup lang="ts">
import { computed, useAttrs, type Component } from 'vue'

import defaults from './shimmer/defaults.json'

defineOptions({ inheritAttrs: false })

const props = defineProps<{ name: string }>()
const attrs = useAttrs()

const files = import.meta.glob<Component>('./shimmer/**/*.vue', { eager: true, import: 'default' })

const component = computed(() => {
    const path = props.name.replace(/\./g, '/')
    return files[`./shimmer/${path}.vue`] ?? files[`./shimmer/${path}/index.vue`] ?? null
})

const bound = computed(() => {
    const declared = (defaults as Record<string, Record<string, unknown>>)[props.name] ?? {}
    const out: Record<string, unknown> = { ...declared }
    for (const [key, value] of Object.entries(attrs)) {
        if (value !== undefined) {
            out[key.replace(/-([a-z])/g, (_, c: string) => c.toUpperCase())] = value
        }
    }
    return out
})
</script>

<template>
    <component :is="component" v-if="component" v-bind="bound" />
</template>
