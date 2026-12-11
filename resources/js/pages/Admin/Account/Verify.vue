<!-- Ported from resources/views/admin/account/verify.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import GuestLayout from '@admin/layouts/GuestLayout.vue'

defineOptions({ layout: GuestLayout })
</script>

<template>
    <Head :title="$t('admin::app.users.verify.title')" />

        <div class="flex h-screen items-center justify-center px-4">
            <div class="flex w-full max-w-105 flex-col items-center gap-6">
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
                <!-- Card -->
                <div class="box-shadow w-full overflow-hidden rounded-xl bg-white dark:bg-gray-900">
                    <!-- Header -->
                    <div class="flex flex-col items-center gap-2 px-8 pt-8 text-center">
                        <!-- Lock Badge -->
                        <div class="mb-2 flex h-14 w-14 items-center justify-center rounded-full bg-blue-50 dark:bg-blue-950">
                            <svg
                                xmlns="http://www.w3.org/2000/svg"
                                fill="none"
                                viewBox="0 0 24 24"
                                stroke-width="1.8"
                                stroke="currentColor"
                                class="h-7 w-7 text-blue-600 dark:text-blue-400"
                            >
                                <path
                                    stroke-linecap="round"
                                    stroke-linejoin="round"
                                    d="M16.5 10.5V6.75a4.5 4.5 0 1 0-9 0v3.75m-.75 11.25h10.5a2.25 2.25 0 0 0 2.25-2.25v-6.75a2.25 2.25 0 0 0-2.25-2.25H6.75a2.25 2.25 0 0 0-2.25 2.25v6.75a2.25 2.25 0 0 0 2.25 2.25Z"
                                />
                            </svg>
                        </div>

                        <p class="text-xl font-bold text-gray-800 dark:text-white">
                            {{ $t('admin::app.users.verify.title') }}
    </p>

                        <p class="text-sm leading-relaxed text-gray-500 dark:text-gray-300">
                            {{ $t('admin::app.users.verify.enter-code') }}
    </p>
                    </div>

                    <!-- Verification Form -->
                    <AdminForm :action="$route('admin.two_factor.verify.store')" method="POST" class="w-full" v-slot="{ meta, errors, setValues, setFieldError }">
                        <div class="px-8 py-6">
                            <FormField>
                                <FormLabel class="required text-xs! font-semibold! uppercase! tracking-wide! text-gray-500! dark:text-gray-300!">
                                    {{ $t('admin::app.users.verify.code-label') }}
    </FormLabel>
                                <FormControl type="text" class="text-center font-semibold py-3! text-xl! tracking-[0.35em]! placeholder:tracking-normal! placeholder:text-base placeholder:font-normal" id="code" name="code" rules="required|numeric|digits:6" inputmode="numeric" maxlength="6" autocomplete="one-time-code" :autofocus="true" :label="$t('admin::app.users.verify.code-label')" :placeholder="$t('admin::app.users.verify.code-placeholder')" />
                                <FormError control-name="code" />
    </FormField>
                            <!-- Verify Button -->
                            <button
                                type="submit"
                                class="primary-button mt-2 w-full justify-center! py-2.5! text-base"
                                :aria-label="$t('admin::app.users.verify.verify-code')"
                            >
                                {{ $t('admin::app.users.verify.verify-code') }}
    </button>
                        </div>
                    </AdminForm>
                    <!-- Back / Logout -->
                    <div class="border-t px-8 py-4 text-center dark:border-gray-800">
                        <AdminForm method="DELETE" :action="$route('admin.session.destroy')" id="adminLogout" v-slot="{ meta, errors, setValues, setFieldError }">
                        </AdminForm>
                        <button
                            type="button"
                            class="text-sm font-medium text-gray-500 transition-all hover:text-blue-600 dark:text-gray-300 dark:hover:text-blue-400"
                            onclick="event.preventDefault(); document.getElementById('adminLogout').submit();"
                        >
                            {{ $t('admin::app.users.verify.back') }}
    </button>
                    </div>
                </div>

                <!-- Powered By -->
                <div class="text-sm font-normal">
                    {{ $t('admin::app.users.sessions.powered-by-description', { 'bagisto': '<a class=\x22text-blue-600 hover:underline\x22 href=\x22https://bagisto.com/en/\x22>Bagisto</a>', 'webkul': '<a class=\x22text-blue-600 hover:underline\x22 href=\x22https://webkul.com/\x22>Webkul</a>' }) }}
    </div>
            </div>
        </div>
</template>
