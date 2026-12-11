<!-- Ported from resources/views/admin/sales/rma/returns/create.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VAdminNewRma from '../../../../../admin/screens/sales/rma/returns/create/VAdminNewRma.vue'
</script>

<template>
    <Head :title="$t('admin::app.sales.rma.create-rma.create-title')" />

        <!-- Title of the page -->

        <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
            <!-- Heading -->
            <h1 class="text-xl font-bold text-gray-800 dark:text-white">
                {{ $t('admin::app.sales.rma.create-rma.create-title') }}
    </h1>

            <div class="flex items-center gap-x-2.5">
                <a
                    :href="$route('admin.sales.rma.requests.index')"
                    class="transparent-button hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800"
                >
                    {{ $t('admin::app.settings.channels.edit.back-btn') }}
    </a>
            </div>
        </div>

        <v-admin-new-rma />
</template>
