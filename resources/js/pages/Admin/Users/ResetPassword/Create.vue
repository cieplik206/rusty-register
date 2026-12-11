<!-- Ported from resources/views/admin/users/reset-password/create.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import GuestLayout from '@admin/layouts/GuestLayout.vue'

defineOptions({ layout: GuestLayout })
</script>

<template>
    <Head :title="$t('admin::app.users.reset-password.title')" />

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
                    <!-- Login Form -->
                    <AdminForm :action="$route('admin.reset_password.store')" v-slot="{ meta, errors, setValues, setFieldError }">
                        <div class="p-4">
                            <p class="text-xl font-bold text-gray-800 dark:text-white">
                                {{ $t('admin::app.users.reset-password.title') }}
    </p>
                        </div>

                        <FormControl type="hidden" name="token" :value="$page.props.token" />
                        <div class="border-y p-4 dark:border-gray-800">
                            <!-- Email -->
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.users.reset-password.email') }}
    </FormLabel>
                                <FormControl type="email" class="w-63.5 max-w-full" id="email" name="email" rules="required|email" :label="$t('admin::app.users.reset-password.email')" :placeholder="$t('admin::app.users.reset-password.email')" />
                                <FormError control-name="email" />
    </FormField>
                            <!-- Password -->
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.users.reset-password.password') }}
    </FormLabel>
                                <FormControl type="password" class="w-63.5 max-w-full" id="password" name="password" rules="required|min:6" :label="$t('admin::app.users.reset-password.password')" :placeholder="$t('admin::app.users.reset-password.password')" ref="password" />
                                <FormError control-name="password" />
    </FormField>
                            <!-- Confirm Password -->
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.users.reset-password.confirm-password') }}
    </FormLabel>
                                <FormControl type="password" class="w-63.5 max-w-full" id="password_confirmation" name="password_confirmation" rules="confirmed:@password" :label="$t('admin::app.users.reset-password.confirm-password')" :placeholder="$t('admin::app.users.reset-password.confirm-password')" ref="password" />
                                <FormError control-name="password_confirmation" />
    </FormField>
    </div>

                        <div class="flex items-center justify-between p-4">
                            <!-- Back Button-->
                            <a
                                class="cursor-pointer text-xs font-semibold leading-6 text-blue-600"
                                :href="$route('admin.session.create')"
                            >
                                {{ $t('admin::app.users.reset-password.back-link-title') }}
    </a>

                            <!-- Submit Button -->
                            <button
                                class="cursor-pointer rounded-md border border-blue-700 bg-blue-600 px-3.5 py-1.5 font-semibold text-gray-50">
                                {{ $t('admin::app.users.reset-password.submit-btn') }}
    </button>
                        </div>
                    </AdminForm>
    </div>

                <!-- Powered By -->
                <div class="text-sm font-normal">
                    {{ $t('admin::app.users.reset-password.powered-by-description', { 'bagisto': '<a class=\x22text-blue-600 hover:underline\x22 href=\x22https://bagisto.com/en/\x22>Bagisto</a>', 'webkul': '<a class=\x22text-blue-600 hover:underline\x22 href=\x22https://webkul.com/\x22>Webkul</a>' }) }}
    </div>
            </div>
        </div>
</template>
