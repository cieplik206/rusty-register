<!-- Ported from resources/views/admin/catalog/products/edit/types/downloadable.html -->
<script setup lang="ts">
import VDownloadableLinks from './VDownloadableLinks.vue'
import VDownloadableSamples from './VDownloadableSamples.vue'
import { useFormErrors } from 'vee-validate'

const errors = useFormErrors()
</script>

<template>
    <v-downloadable-links :errors="errors" />

    <v-downloadable-samples :errors="errors" />
</template>
