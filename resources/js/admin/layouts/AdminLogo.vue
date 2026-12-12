<script setup lang="ts">
import { computed } from 'vue'
import { $storageUrl, panel } from '@admin/runtime'

const logo = computed(() => panel().core.configs['general.design.admin_logo.logo_image'])
</script>

<template>
    <img v-if="logo" :src="$storageUrl(logo)" :alt="panel().app.name" />
    <slot v-else />
</template>
