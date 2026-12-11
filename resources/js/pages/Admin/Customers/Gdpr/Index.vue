<!-- Ported from resources/views/admin/customers/gdpr/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VCreateGdpr from '../../../../admin/screens/customers/gdpr/index/VCreateGdpr.vue'
</script>

<template>
    <Head :title="$t('admin::app.customers.gdpr.index.title')" />

        <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
            <p class="py-3 text-xl font-bold text-gray-800 dark:text-white">
                {{ $t('admin::app.customers.gdpr.index.title') }}
    </p>

            <DataTableExport :src="$route('admin.customers.gdpr.index')" />
    </div>

        <v-create-gdpr />
</template>
