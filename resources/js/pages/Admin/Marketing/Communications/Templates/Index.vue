<!-- Ported from resources/views/admin/marketing/communications/templates/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
</script>

<template>
    <Head :title="$t('admin::app.marketing.communications.templates.index.title')" />

        <div class="flex justify-between gap-4 max-sm:flex-wrap">
            <p class="text-xl font-bold text-gray-800 dark:text-white">
                {{ $t('admin::app.marketing.communications.templates.index.title') }}
    </p>

            <div class="flex items-center gap-x-2.5">
                <template v-if="$can('marketing.communications.email_templates.create')">
    <a :href="$route('admin.marketing.communications.email_templates.create')">
                        <div class="primary-button">
                            {{ $t('admin::app.marketing.communications.templates.index.create-btn') }}
    </div>
                    </a>
                </template>
    </div>
        </div>

        <DataTable :src="$route('admin.marketing.communications.email_templates.index')" />
</template>
