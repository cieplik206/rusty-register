<!-- Ported from resources/views/admin/marketing/promotions/catalog-rules/edit.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VCatalogRuleEditForm from '../../../../../admin/screens/marketing/promotions/catalog-rules/edit/VCatalogRuleEditForm.vue'
</script>

<template>
    <Head :title="$t('admin::app.marketing.promotions.catalog-rules.edit.title')" />

        <AdminForm :action="$route('admin.marketing.promotions.catalog_rules.update', $page.props.catalogRule?.id)" method="PUT" enctype="multipart/form-data" v-slot="{ meta, errors, setValues, setFieldError }">

            <div class="mt-3 flex items-center justify-between gap-4 max-sm:flex-wrap">
                <p class="text-xl font-bold text-gray-800 dark:text-white">
                    {{ $t('admin::app.marketing.promotions.catalog-rules.edit.title') }}
    </p>

                <div class="flex items-center gap-x-2.5">
                    <!-- Back Button -->
                    <a
                        :href="$route('admin.marketing.promotions.catalog_rules.index')"
                        class="transparent-button hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800"
                    >
                        {{ $t('admin::app.marketing.promotions.catalog-rules.edit.back-btn') }}
    </a>

                    <!-- Save button -->
                    <button
                        type="submit"
                        class="primary-button"
                    >
                        {{ $t('admin::app.marketing.promotions.catalog-rules.edit.save-btn') }}
    </button>
                </div>
            </div>

            <div class="mt-3.5 grid w-full gap-2 rounded-xs border border-blue-200 bg-blue-50 p-3 dark:border-gray-800 dark:bg-gray-900 dark:text-white">
                <p class="flex items-center gap-2">
                    <i class="icon-information shrink-0 rounded-full bg-blue-200 text-2xl text-blue-600 dark:text-blue-600!"></i>

                    {{ $t('admin::app.marketing.promotions.catalog-rules.queue-note') }}
    </p>
            </div>

            <!-- Edit Catalog form -->
            <v-catalog-rule-edit-form />

        </AdminForm>

                <!-- v catalog rule edit form template -->

            <!-- v catalog rule edit form component -->

            <!-- v catalog rule condition item form template -->

            <!-- v catalog rule condition item component -->
</template>
