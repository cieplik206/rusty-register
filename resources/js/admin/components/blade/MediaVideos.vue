<!-- `admin::media.videos`: video upload with previews, reordering and removal. -->
<script setup lang="ts">
import { inject } from 'vue'

import VMediaVideos from '../internal/media/videos/VMediaVideos.vue'

withDefaults(
    defineProps<{
        name?: string
        allowMultiple?: boolean
        uploadedVideos?: unknown[]
        width?: string
        height?: string
        enableSeo?: boolean
        metaName?: string
        acceptedTypes: string
        maxSize?: number | string
    }>(),
    {
        name: 'images',
        allowMultiple: false,
        uploadedVideos: () => [],
        width: '210px',
        height: '120px',
        enableSeo: false,
        metaName: '',
        maxSize: 0,
    },
)
const form = inject<{ errors?: Record<string, any>; setFieldError?: Function }>('adminFormSlot', {})
</script>

<template>
    <VMediaVideos
        :name="name"
        :allow-multiple="allowMultiple"
        :enable-seo="enableSeo"
        :meta-name="metaName"
        :accepted-types="acceptedTypes"
        :max-size="Number(maxSize) || 0"
        :uploaded-videos="uploadedVideos"
        :width="width"
        :height="height"
        :errors="form.errors"
        :set-field-error="form.setFieldError"
    />
</template>
