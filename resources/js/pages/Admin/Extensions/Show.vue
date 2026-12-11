<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import SectionOutlet from '@admin/sections/SectionOutlet.vue'
import type { ResolvedSection } from '@admin/sections/types'
defineProps<{title:string;sections:ResolvedSection[]}>()
</script>
<template>
    <Head :title="title" />
    <h1 class="mb-4 text-xl font-semibold">{{ title }}</h1>
    <SectionOutlet mount="admin.extension.page" :sections="sections" />
</template>
