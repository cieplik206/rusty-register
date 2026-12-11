<!-- Ported from resources/views/admin/users/forget-password/create.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import GuestLayout from '@admin/layouts/GuestLayout.vue'

defineOptions({ layout: GuestLayout })
</script>

<template>
    <Head :title="$t('admin::app.users.forget-password.create.page-title')" />

        <!-- Page Title -->

        <div class="flex h-screen items-center justify-center">
            <div class="flex flex-col items-center gap-5">
                <!-- Logo -->
                <template v-if="$truthy(($core.getConfigData('general.design.admin_logo.logo_image')))">
    <img
                        class="h-10 w-27.5"
                        :src="$storageUrl(($core.getConfigData('general.design.admin_logo.logo_image')))"
                        :alt="$config('app.name')"
                    />
                </template><template v-else>
    <img
                        class="w-max"
                        :src="$asset('images/logo.svg')"
                        :alt="$config('app.name')"
                    />
                </template>
                <div class="box-shadow flex min-w-75 flex-col rounded-md bg-white dark:bg-gray-900">
                    <!-- Forget Password Form -->
                    <AdminForm :action="$route('admin.forget_password.store')" v-slot="{ meta, errors, setValues, setFieldError }">
                        <div class="p-4">
                            <p class="text-xl font-bold text-gray-800 dark:text-white">
                                {{ $t('admin::app.users.forget-password.create.title') }}
    </p>
                        </div>

                        <div class="border-y p-4 dark:border-gray-800">
                            <!-- Registered Email -->
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.users.forget-password.create.email') }}
    </FormLabel>
                                <FormControl type="email" class="w-63.5 max-w-full" id="email" name="email" rules="required|email" :value="$old('email')" :label="$t('admin::app.users.forget-password.create.email')" :placeholder="$t('admin::app.users.forget-password.create.email')" />
                                <FormError control-name="email" />
    </FormField>
    </div>

                        <div class="flex items-center justify-between p-4">
                            <!-- Back to Sign In link -->
                            <a
                                class="cursor-pointer text-xs font-semibold leading-6 text-blue-600"
                                :href="$route('admin.session.create')"
                            >
                                {{ $t('admin::app.users.forget-password.create.sign-in-link') }}
    </a>

                            <!-- Form Submit Button -->
                            <button
                                class="cursor-pointer rounded-md border border-blue-700 bg-blue-600 px-3.5 py-1.5 font-semibold text-gray-50">
                                {{ $t('admin::app.users.forget-password.create.submit-btn') }}
    </button>
                        </div>
                    </AdminForm>
    </div>

                <!-- Powered By -->
                <div class="text-sm font-normal">
                    {{ $t('admin::app.users.forget-password.create.powered-by-description', { 'bagisto': '<a class=\x22text-blue-600 hover:underline\x22 href=\x22https://bagisto.com/en/\x22>Bagisto</a>', 'webkul': '<a class=\x22text-blue-600 hover:underline\x22 href=\x22https://webkul.com/\x22>Webkul</a>' }) }}
    </div>
            </div>
        </div>
</template>
