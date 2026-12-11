<!-- Ported from resources/views/admin/errors/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import GuestLayout from '@admin/layouts/GuestLayout.vue'

defineOptions({ layout: GuestLayout })
</script>

<template>
    <Head :title="$t($cat('admin::app.errors.', $page.props.errorCode, '.title'))" />

        <!-- Page Title -->

        <!-- Error page Information -->
    	<div class="flex h-screen items-center justify-center bg-white dark:bg-gray-900">
            <div class="flex max-w-186.25 items-center gap-5">
                <div class="w-full">

                    <img
                        class="mb-6 h-10"
                        :src="(($truthy($core.getConfigData('general.design.admin_logo.logo_image')) ? $storageUrl($core.getConfigData('general.design.admin_logo.logo_image')) : $asset('images/logo.svg')))"
                        id="logo-image"
                        :alt="$config('app.name')"
                    />

    				<div class="text-[38px] font-bold text-gray-800 dark:text-white">
                        {{ $page.props.errorCode }}
                    </div>

                    <p class="mb-6 text-sm text-gray-800">
                        {{ $t($cat('admin::app.errors.', $page.props.errorCode, '.description')) }}
    </p>

                    <div class="mb-6">
                        <div class="flex items-center gap-2.5">
                            <a
                                onclick="history.back()"
                                class="text-sm font-semibold text-blue-600 transition-all hover:underline"
                            >
                                {{ $t('admin::app.errors.go-back') }}
    </a>

                            <span>
                                <svg xmlns="http://www.w3.org/2000/svg" width="6" height="7" viewBox="0 0 6 7" fill="none">
                                    <circle cx="3" cy="3.5" r="3" fill="#9CA3AF"/>
                                </svg>
                            </span>

                            <a
                                :href="$route('admin.dashboard.index')"
                                class="text-sm font-semibold text-blue-600 transition-all hover:underline"
                            >
                                {{ $t('admin::app.errors.dashboard') }}
    </a>
                        </div>
                    </div>

                    <p class="text-sm text-gray-800">
                        <span v-html="$tHtml('admin::app.errors.support', { 'link': $cat('mailto:', ($core.getAdminEmailDetails()?.['email'] ?? 'support@example.com')), 'email': ($core.getAdminEmailDetails()?.['email'] ?? 'support@example.com'), 'class': 'font-semibold text-blue-600 transition-all hover:underline' })"></span>
    </p>
                </div>

                <div class="w-full">
                    <img :src="$asset('images/error.svg')" />
                </div>
            </div>
    	</div>
</template>
