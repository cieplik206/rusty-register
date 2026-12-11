<!-- Ported from resources/views/admin/settings/roles/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
</script>

<template>
    <Head :title="$t('admin::app.settings.roles.index.title')" />

        <!-- Page Title -->

        <div class="flex items-center justify-between">
            <p class="text-xl font-bold text-gray-800 dark:text-white">
                {{ $t('admin::app.settings.roles.index.title') }}
    </p>

            <div class="flex items-center gap-x-2.5">
                <!-- Add Role Button -->
                <template v-if="$can('settings.roles.create')">
                    <a
                        :href="$route('admin.settings.roles.create')"
                        class="primary-button"
                    >
                        {{ $t('admin::app.settings.roles.index.create-btn') }}
    </a>
                </template>
    </div>
        </div>

        <DataTable :src="$route('admin.settings.roles.index')" />
</template>
