<!-- `ListPage`: a list screen — the header with its actions, then the list (usually a `DataTable`). -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'

import PageHeader from './PageHeader.vue'

defineProps<{ title: string }>()
</script>

<template>
    <Head :title="title" />
    <PageHeader :title="title">
        <template #actions><slot name="actions" /></template>
    </PageHeader>
    <slot />
</template>
