<!-- Ported from resources/views/admin/marketing/promotions/cart-rules/create.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VCartRuleCreateForm from '../../../../../admin/screens/marketing/promotions/cart-rules/create/VCartRuleCreateForm.vue'
</script>

<template>
    <Head :title="$t('admin::app.marketing.promotions.cart-rules.create.title')" />

        <AdminForm :action="$route('admin.marketing.promotions.cart_rules.store')" enctype="multipart/form-data" v-slot="{ meta, errors, setValues, setFieldError }">

            <div class="mt-3 flex items-center justify-between gap-4 max-sm:flex-wrap">
                <p class="text-xl font-bold text-gray-800 dark:text-white">
                    {{ $t('admin::app.marketing.promotions.cart-rules.create.title') }}
    </p>

                <div class="flex items-center gap-x-2.5">
                    <!-- Back Button -->
                    <a
                        :href="$route('admin.marketing.promotions.cart_rules.index')"
                        class="transparent-button hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800"
                    >
                        {{ $t('admin::app.account.edit.back-btn') }}
    </a>

                    <!-- Save button -->
                    <button
                        type="submit"
                        class="primary-button"
                    >
                        {{ $t('admin::app.marketing.promotions.cart-rules.create.save-btn') }}
    </button>
                </div>
            </div>

            <v-cart-rule-create-form />

        </AdminForm>

                <!-- v cart rules create form template -->

            <!-- v catalog rule condition item form template -->

            <!-- v catalog rule condition item component -->
</template>
