<!--
    `DetailPage`: a record's screen — the header with a back link, badges and actions, then a main
    column and a side column (one column below `xl`).
-->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'

import PageHeader from './PageHeader.vue'

defineProps<{ title: string; backUrl?: string }>()
</script>

<template>
    <Head :title="title" />
    <PageHeader :title="title" :back-url="backUrl">
        <template #badges><slot name="badges" /></template>
        <template #actions><slot name="actions" /></template>
        <template #below><slot name="toolbar" /></template>
    </PageHeader>

    <div class="mt-3.5 flex gap-2.5 max-xl:flex-wrap">
        <div class="flex flex-1 flex-col gap-2 max-xl:flex-auto"><slot /></div>
        <div v-if="$slots.side" class="flex w-90 max-w-full flex-col gap-2 max-sm:w-full"><slot name="side" /></div>
    </div>
</template>
