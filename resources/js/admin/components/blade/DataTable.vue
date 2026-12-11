<!--
    `admin::datagrid`: a server-driven list with search, filters, saved filters, sorting,
    pagination and mass actions. `src` is the list's JSON endpoint; `ref` exposes `get()`.
-->
<script setup lang="ts">
import { provide, ref } from 'vue'

import VDatagrid from '../internal/datagrid/VDatagrid.vue'
import { forwardExpose } from './attrs'

const props = withDefaults(
    defineProps<{
        src: string
        isMultiRow?: boolean
        shimmerColumns?: number
        shimmerMultiRow?: unknown
        shimmerMassAction?: unknown
    }>(),
    { isMultiRow: false, shimmerColumns: 6 },
)

provide('datagridShimmer', {
    columns: props.shimmerColumns,
    multiRow: props.shimmerMultiRow ?? props.isMultiRow,
    massAction: props.shimmerMassAction,
})

// The screens' own row, header and toolbar templates: the list's state, as Bagisto's datagrid gave it.
defineSlots<Record<string, (props: Record<string, any>) => any>>()

const inner = ref()
defineExpose(forwardExpose(inner))
</script>

<template>
    <VDatagrid ref="inner" :src="src">
        <template v-for="(_, name) in $slots" #[name]="slotProps">
            <slot :name="name" v-bind="slotProps ?? {}" />
        </template>
    </VDatagrid>
</template>
