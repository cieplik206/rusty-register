<!-- Ported from resources/views/admin/sales/eu-withdrawals/view.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import './View.view.js'
</script>

<template>
    <Head :title="$t('admin::app.eu-withdrawal.view.title', { 'uuid': $page.props.withdrawal?.uuid })" />

        <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
            <div class="flex items-center gap-2.5">
                <p class="py-3 text-xl font-bold leading-6 text-gray-800 dark:text-white">
                    {{ $t('admin::app.eu-withdrawal.view.heading') }}
                    <span class="ml-1 font-mono text-base text-gray-500 dark:text-gray-400">
                        #{{ $page.props.withdrawal?.id }}
                    </span>
                </p>

                <span :class="`inline-flex items-center rounded-full px-3 py-1 text-xs font-medium ${($page.props.withdrawal?.status_badge)}`">
                    {{ $t($cat('admin::app.eu-withdrawal.status.', $page.props.withdrawal?.status)) }}
    </span>

                <template v-if="$truthy($page.props.withdrawal?.is_guest)">
    <span class="inline-flex items-center rounded-full bg-gray-100 px-3 py-1 text-xs font-medium text-gray-700 dark:bg-gray-800 dark:text-gray-300">
                        {{ $t('admin::app.eu-withdrawal.view.guest-badge') }}
    </span>
                </template>
    </div>

            <a
                :href="$route('admin.sales.eu_withdrawals.index')"
                class="transparent-button hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800"
            >
                {{ $t('admin::app.eu-withdrawal.view.back') }}
    </a>
        </div>

        <div class="mt-3.5 flex gap-2.5 max-xl:flex-wrap">

            <div class="flex flex-1 flex-col gap-2.5 max-xl:flex-auto">

                <div class="box-shadow rounded-sm bg-white dark:bg-gray-900">
                    <div class="flex items-center justify-between border-b border-slate-300 p-4 dark:border-gray-800">
                        <p class="text-base font-semibold text-gray-800 dark:text-white">
                            {{ $t('admin::app.eu-withdrawal.view.evidence') }}
    </p>

                        <p class="text-xs text-gray-500 dark:text-gray-400">
                            {{ $t('admin::app.eu-withdrawal.view.evidence-note') }}
    </p>
                    </div>

                    <div class="grid grid-cols-1 divide-y divide-slate-200 dark:divide-gray-800 sm:grid-cols-2 sm:divide-x sm:divide-y-0">
                        <div class="px-4 py-4">
                            <p class="text-xs font-medium uppercase tracking-wide text-gray-500 dark:text-gray-400">
                                {{ $t('admin::app.eu-withdrawal.view.received-at') }}
    </p>

                            <p class="mt-1 text-sm font-medium text-gray-800 dark:text-white">
                                {{ $page.props.withdrawal?.received_at_formatted }}
                            </p>
                        </div>

                        <div class="px-4 py-4">
                            <p class="text-xs font-medium uppercase tracking-wide text-gray-500 dark:text-gray-400">
                                {{ $t('admin::app.eu-withdrawal.view.uuid') }}
    </p>

                            <div class="mt-1 flex items-center gap-2 rounded-lg border border-slate-200 bg-gray-50 px-3 py-2 dark:border-gray-800 dark:bg-gray-950">
                                <code class="flex-1 break-all font-mono text-sm text-gray-800 dark:text-gray-200">
                                    {{ $page.props.withdrawal?.uuid }}
                                </code>

                                <button
                                    type="button"
                                    :title="$t('admin::app.eu-withdrawal.view.copy-reference')"
                                    :data-eu-clipboard="$page.props.withdrawal?.uuid"
                                    :data-eu-clipboard-message="$t('admin::app.eu-withdrawal.view.reference-copied')"
                                    class="grid h-7 w-7 shrink-0 place-items-center rounded-md text-gray-500 transition-all hover:bg-gray-200 hover:text-gray-800 dark:text-gray-400 dark:hover:bg-gray-800 dark:hover:text-gray-100"
                                >
                                    <span class="icon-copy text-lg"></span>
                                </button>
                            </div>
                        </div>

                        <div class="px-4 py-4">
                            <p class="text-xs font-medium uppercase tracking-wide text-gray-500 dark:text-gray-400">
                                {{ $t('admin::app.eu-withdrawal.view.order') }}
    </p>

                            <p class="mt-1 text-sm font-medium">
                                <a
                                    class="text-blue-600 hover:underline dark:text-blue-400"
                                    :href="$route('admin.sales.orders.view', $page.props.withdrawal?.order_id)"
                                >
                                    #{{ ($page.props.withdrawal?.order?.increment_id ?? $page.props.withdrawal?.order_id) }}
                                </a>
                            </p>
                        </div>

                        <div class="px-4 py-4">
                            <p class="text-xs font-medium uppercase tracking-wide text-gray-500 dark:text-gray-400">
                                {{ $t('admin::app.eu-withdrawal.view.customer-email') }}
    </p>

                            <p class="mt-1 break-all text-sm font-medium text-gray-800 dark:text-white">
                                {{ $page.props.withdrawal?.customer_email }}
                            </p>
                        </div>

                        <div class="px-4 py-4">
                            <p class="text-xs font-medium uppercase tracking-wide text-gray-500 dark:text-gray-400">
                                {{ $t('admin::app.eu-withdrawal.view.channel') }}
    </p>

                            <p class="mt-1 text-sm font-medium text-gray-800 dark:text-white">
                                {{ ($page.props.withdrawal?.channel?.code ?? '—') }}
                            </p>
                        </div>

                        <div class="px-4 py-4">
                            <p class="text-xs font-medium uppercase tracking-wide text-gray-500 dark:text-gray-400">
                                {{ $t('admin::app.eu-withdrawal.view.locale') }}
    </p>

                            <p class="mt-1 text-sm font-medium text-gray-800 dark:text-white">
                                {{ $page.props.withdrawal?.locale }}
                            </p>
                        </div>
                    </div>

                    <template v-if="$truthy($page.props.withdrawal?.reason_text)">
    <div class="border-t border-slate-200 px-4 py-4 dark:border-gray-800">
                            <p class="text-xs font-medium uppercase tracking-wide text-gray-500 dark:text-gray-400">
                                {{ $t('admin::app.eu-withdrawal.view.reason') }}
    </p>

                            <p class="mt-1 whitespace-pre-wrap text-sm text-gray-800 dark:text-white">{{ $page.props.withdrawal?.reason_text }}</p>
                        </div>
                    </template>
    </div>

                <div class="box-shadow rounded-sm bg-white dark:bg-gray-900">
                    <div class="flex justify-between p-4">
                        <p class="text-base font-semibold text-gray-800 dark:text-white">
                            {{ $t('admin::app.eu-withdrawal.view.timeline') }}
    </p>
                    </div>

                    <ol class="grid gap-0">
                        <li class="flex gap-3 border-t border-slate-200 px-4 py-3 dark:border-gray-800">
                            {{ ({ 'done': '<span class=\x22mt-0.5 grid h-7 w-7 shrink-0 place-items-center rounded-full bg-emerald-500 text-white shadow-xs ring-4 ring-emerald-100 dark:bg-emerald-500 dark:ring-emerald-900/40\x22><svg class=\x22h-4 w-4\x22 viewBox=\x220 0 20 20\x22 fill=\x22currentColor\x22 aria-hidden=\x22true\x22><path fill-rule=\x22evenodd\x22 d=\x22M16.704 5.292a1 1 0 010 1.414l-7.999 8a1 1 0 01-1.413 0l-4-3.999a1 1 0 011.413-1.415L8 12.585l7.295-7.293a1 1 0 011.41 0z\x22 clip-rule=\x22evenodd\x22/></svg></span>', 'declined': '<span class=\x22mt-0.5 grid h-7 w-7 shrink-0 place-items-center rounded-full bg-red-500 text-white shadow-xs ring-4 ring-red-100 dark:bg-red-500 dark:ring-red-900/40\x22><svg class=\x22h-4 w-4\x22 viewBox=\x220 0 20 20\x22 fill=\x22currentColor\x22 aria-hidden=\x22true\x22><path fill-rule=\x22evenodd\x22 d=\x22M4.293 4.293a1 1 0 011.414 0L10 8.586l4.293-4.293a1 1 0 111.414 1.414L11.414 10l4.293 4.293a1 1 0 01-1.414 1.414L10 11.414l-4.293 4.293a1 1 0 01-1.414-1.414L8.586 10 4.293 5.707a1 1 0 010-1.414z\x22 clip-rule=\x22evenodd\x22/></svg></span>', 'warning': '<span class=\x22mt-0.5 grid h-7 w-7 shrink-0 place-items-center rounded-full bg-amber-500 text-white shadow-xs ring-4 ring-amber-100 dark:bg-amber-500 dark:ring-amber-900/40\x22><svg class=\x22h-4 w-4\x22 viewBox=\x220 0 20 20\x22 fill=\x22currentColor\x22 aria-hidden=\x22true\x22><path fill-rule=\x22evenodd\x22 d=\x22M8.485 2.495c.673-1.167 2.357-1.167 3.03 0l6.28 10.875c.673 1.167-.17 2.625-1.516 2.625H3.72c-1.347 0-2.189-1.458-1.515-2.625L8.485 2.495zM10 5a.75.75 0 01.75.75v3.5a.75.75 0 01-1.5 0v-3.5A.75.75 0 0110 5zm0 9a1 1 0 100-2 1 1 0 000 2z\x22 clip-rule=\x22evenodd\x22/></svg></span>', 'pending': '<span class=\x22mt-0.5 grid h-7 w-7 shrink-0 place-items-center rounded-full border-2 border-dashed border-gray-300 bg-white ring-4 ring-gray-100 dark:border-gray-600 dark:bg-gray-900 dark:ring-gray-800\x22></span>' })?.['done'] }}

                            <div class="flex-1">
                                <p class="text-sm font-medium text-gray-800 dark:text-white">
                                    {{ $t('admin::app.eu-withdrawal.view.timeline-received') }}
    </p>

                                <p class="mt-0.5 text-xs text-gray-600 dark:text-gray-400">
                                    {{ $t('admin::app.eu-withdrawal.view.timeline-received-desc') }}
    </p>

                                <p class="mt-1 text-xs text-gray-500 dark:text-gray-500">
                                    {{ $page.props.withdrawal?.received_at_formatted }}
                                </p>
                            </div>
                        </li>

                        <li class="flex gap-3 border-t border-slate-200 px-4 py-3 dark:border-gray-800">
                            <template v-if="$truthy($page.props.withdrawal?.confirmation_sent_at)">                            {{ ({ 'done': '<span class=\x22mt-0.5 grid h-7 w-7 shrink-0 place-items-center rounded-full bg-emerald-500 text-white shadow-xs ring-4 ring-emerald-100 dark:bg-emerald-500 dark:ring-emerald-900/40\x22><svg class=\x22h-4 w-4\x22 viewBox=\x220 0 20 20\x22 fill=\x22currentColor\x22 aria-hidden=\x22true\x22><path fill-rule=\x22evenodd\x22 d=\x22M16.704 5.292a1 1 0 010 1.414l-7.999 8a1 1 0 01-1.413 0l-4-3.999a1 1 0 011.413-1.415L8 12.585l7.295-7.293a1 1 0 011.41 0z\x22 clip-rule=\x22evenodd\x22/></svg></span>', 'declined': '<span class=\x22mt-0.5 grid h-7 w-7 shrink-0 place-items-center rounded-full bg-red-500 text-white shadow-xs ring-4 ring-red-100 dark:bg-red-500 dark:ring-red-900/40\x22><svg class=\x22h-4 w-4\x22 viewBox=\x220 0 20 20\x22 fill=\x22currentColor\x22 aria-hidden=\x22true\x22><path fill-rule=\x22evenodd\x22 d=\x22M4.293 4.293a1 1 0 011.414 0L10 8.586l4.293-4.293a1 1 0 111.414 1.414L11.414 10l4.293 4.293a1 1 0 01-1.414 1.414L10 11.414l-4.293 4.293a1 1 0 01-1.414-1.414L8.586 10 4.293 5.707a1 1 0 010-1.414z\x22 clip-rule=\x22evenodd\x22/></svg></span>', 'warning': '<span class=\x22mt-0.5 grid h-7 w-7 shrink-0 place-items-center rounded-full bg-amber-500 text-white shadow-xs ring-4 ring-amber-100 dark:bg-amber-500 dark:ring-amber-900/40\x22><svg class=\x22h-4 w-4\x22 viewBox=\x220 0 20 20\x22 fill=\x22currentColor\x22 aria-hidden=\x22true\x22><path fill-rule=\x22evenodd\x22 d=\x22M8.485 2.495c.673-1.167 2.357-1.167 3.03 0l6.28 10.875c.673 1.167-.17 2.625-1.516 2.625H3.72c-1.347 0-2.189-1.458-1.515-2.625L8.485 2.495zM10 5a.75.75 0 01.75.75v3.5a.75.75 0 01-1.5 0v-3.5A.75.75 0 0110 5zm0 9a1 1 0 100-2 1 1 0 000 2z\x22 clip-rule=\x22evenodd\x22/></svg></span>', 'pending': '<span class=\x22mt-0.5 grid h-7 w-7 shrink-0 place-items-center rounded-full border-2 border-dashed border-gray-300 bg-white ring-4 ring-gray-100 dark:border-gray-600 dark:bg-gray-900 dark:ring-gray-800\x22></span>' })?.['done'] }}
                            </template><template v-else-if="$truthy($page.props.withdrawal?.confirmation_error)">                            {{ ({ 'done': '<span class=\x22mt-0.5 grid h-7 w-7 shrink-0 place-items-center rounded-full bg-emerald-500 text-white shadow-xs ring-4 ring-emerald-100 dark:bg-emerald-500 dark:ring-emerald-900/40\x22><svg class=\x22h-4 w-4\x22 viewBox=\x220 0 20 20\x22 fill=\x22currentColor\x22 aria-hidden=\x22true\x22><path fill-rule=\x22evenodd\x22 d=\x22M16.704 5.292a1 1 0 010 1.414l-7.999 8a1 1 0 01-1.413 0l-4-3.999a1 1 0 011.413-1.415L8 12.585l7.295-7.293a1 1 0 011.41 0z\x22 clip-rule=\x22evenodd\x22/></svg></span>', 'declined': '<span class=\x22mt-0.5 grid h-7 w-7 shrink-0 place-items-center rounded-full bg-red-500 text-white shadow-xs ring-4 ring-red-100 dark:bg-red-500 dark:ring-red-900/40\x22><svg class=\x22h-4 w-4\x22 viewBox=\x220 0 20 20\x22 fill=\x22currentColor\x22 aria-hidden=\x22true\x22><path fill-rule=\x22evenodd\x22 d=\x22M4.293 4.293a1 1 0 011.414 0L10 8.586l4.293-4.293a1 1 0 111.414 1.414L11.414 10l4.293 4.293a1 1 0 01-1.414 1.414L10 11.414l-4.293 4.293a1 1 0 01-1.414-1.414L8.586 10 4.293 5.707a1 1 0 010-1.414z\x22 clip-rule=\x22evenodd\x22/></svg></span>', 'warning': '<span class=\x22mt-0.5 grid h-7 w-7 shrink-0 place-items-center rounded-full bg-amber-500 text-white shadow-xs ring-4 ring-amber-100 dark:bg-amber-500 dark:ring-amber-900/40\x22><svg class=\x22h-4 w-4\x22 viewBox=\x220 0 20 20\x22 fill=\x22currentColor\x22 aria-hidden=\x22true\x22><path fill-rule=\x22evenodd\x22 d=\x22M8.485 2.495c.673-1.167 2.357-1.167 3.03 0l6.28 10.875c.673 1.167-.17 2.625-1.516 2.625H3.72c-1.347 0-2.189-1.458-1.515-2.625L8.485 2.495zM10 5a.75.75 0 01.75.75v3.5a.75.75 0 01-1.5 0v-3.5A.75.75 0 0110 5zm0 9a1 1 0 100-2 1 1 0 000 2z\x22 clip-rule=\x22evenodd\x22/></svg></span>', 'pending': '<span class=\x22mt-0.5 grid h-7 w-7 shrink-0 place-items-center rounded-full border-2 border-dashed border-gray-300 bg-white ring-4 ring-gray-100 dark:border-gray-600 dark:bg-gray-900 dark:ring-gray-800\x22></span>' })?.['warning'] }}
                            </template><template v-else>                            {{ ({ 'done': '<span class=\x22mt-0.5 grid h-7 w-7 shrink-0 place-items-center rounded-full bg-emerald-500 text-white shadow-xs ring-4 ring-emerald-100 dark:bg-emerald-500 dark:ring-emerald-900/40\x22><svg class=\x22h-4 w-4\x22 viewBox=\x220 0 20 20\x22 fill=\x22currentColor\x22 aria-hidden=\x22true\x22><path fill-rule=\x22evenodd\x22 d=\x22M16.704 5.292a1 1 0 010 1.414l-7.999 8a1 1 0 01-1.413 0l-4-3.999a1 1 0 011.413-1.415L8 12.585l7.295-7.293a1 1 0 011.41 0z\x22 clip-rule=\x22evenodd\x22/></svg></span>', 'declined': '<span class=\x22mt-0.5 grid h-7 w-7 shrink-0 place-items-center rounded-full bg-red-500 text-white shadow-xs ring-4 ring-red-100 dark:bg-red-500 dark:ring-red-900/40\x22><svg class=\x22h-4 w-4\x22 viewBox=\x220 0 20 20\x22 fill=\x22currentColor\x22 aria-hidden=\x22true\x22><path fill-rule=\x22evenodd\x22 d=\x22M4.293 4.293a1 1 0 011.414 0L10 8.586l4.293-4.293a1 1 0 111.414 1.414L11.414 10l4.293 4.293a1 1 0 01-1.414 1.414L10 11.414l-4.293 4.293a1 1 0 01-1.414-1.414L8.586 10 4.293 5.707a1 1 0 010-1.414z\x22 clip-rule=\x22evenodd\x22/></svg></span>', 'warning': '<span class=\x22mt-0.5 grid h-7 w-7 shrink-0 place-items-center rounded-full bg-amber-500 text-white shadow-xs ring-4 ring-amber-100 dark:bg-amber-500 dark:ring-amber-900/40\x22><svg class=\x22h-4 w-4\x22 viewBox=\x220 0 20 20\x22 fill=\x22currentColor\x22 aria-hidden=\x22true\x22><path fill-rule=\x22evenodd\x22 d=\x22M8.485 2.495c.673-1.167 2.357-1.167 3.03 0l6.28 10.875c.673 1.167-.17 2.625-1.516 2.625H3.72c-1.347 0-2.189-1.458-1.515-2.625L8.485 2.495zM10 5a.75.75 0 01.75.75v3.5a.75.75 0 01-1.5 0v-3.5A.75.75 0 0110 5zm0 9a1 1 0 100-2 1 1 0 000 2z\x22 clip-rule=\x22evenodd\x22/></svg></span>', 'pending': '<span class=\x22mt-0.5 grid h-7 w-7 shrink-0 place-items-center rounded-full border-2 border-dashed border-gray-300 bg-white ring-4 ring-gray-100 dark:border-gray-600 dark:bg-gray-900 dark:ring-gray-800\x22></span>' })?.['pending'] }}
                            </template>
                            <div class="flex-1">
                                <p class="text-sm font-medium text-gray-800 dark:text-white">
                                    {{ $t('admin::app.eu-withdrawal.view.timeline-initial-email') }}
    </p>

                                <template v-if="$truthy($page.props.withdrawal?.confirmation_sent_at)">
    <p class="mt-0.5 text-xs text-gray-600 dark:text-gray-400">
                                        {{ $t('admin::app.eu-withdrawal.view.timeline-initial-email-desc-sent') }}
    </p>

                                    <p class="mt-1 text-xs text-gray-500 dark:text-gray-500">
                                        {{ $page.props.withdrawal?.confirmation_sent_at_formatted }}
                                    </p>
                                </template><template v-else-if="$truthy($page.props.withdrawal?.confirmation_error)">
    <p class="mt-0.5 text-xs text-gray-600 dark:text-gray-400">
                                        {{ $t('admin::app.eu-withdrawal.view.timeline-initial-email-desc-error') }}
    </p>

                                    <p class="mt-1 text-xs text-amber-700 dark:text-amber-300">
                                        {{ $page.props.withdrawal?.confirmation_error }}
                                    </p>
                                </template><template v-else>
    <p class="mt-0.5 text-xs text-gray-600 dark:text-gray-400">
                                        {{ $t('admin::app.eu-withdrawal.view.timeline-initial-email-desc-pending') }}
    </p>
                                </template>
    </div>
                        </li>

                        <li class="flex gap-3 border-t border-slate-200 px-4 py-3 dark:border-gray-800">
                            <template v-if="$truthy($page.props.withdrawal?.declined_at)">                            {{ ({ 'done': '<span class=\x22mt-0.5 grid h-7 w-7 shrink-0 place-items-center rounded-full bg-emerald-500 text-white shadow-xs ring-4 ring-emerald-100 dark:bg-emerald-500 dark:ring-emerald-900/40\x22><svg class=\x22h-4 w-4\x22 viewBox=\x220 0 20 20\x22 fill=\x22currentColor\x22 aria-hidden=\x22true\x22><path fill-rule=\x22evenodd\x22 d=\x22M16.704 5.292a1 1 0 010 1.414l-7.999 8a1 1 0 01-1.413 0l-4-3.999a1 1 0 011.413-1.415L8 12.585l7.295-7.293a1 1 0 011.41 0z\x22 clip-rule=\x22evenodd\x22/></svg></span>', 'declined': '<span class=\x22mt-0.5 grid h-7 w-7 shrink-0 place-items-center rounded-full bg-red-500 text-white shadow-xs ring-4 ring-red-100 dark:bg-red-500 dark:ring-red-900/40\x22><svg class=\x22h-4 w-4\x22 viewBox=\x220 0 20 20\x22 fill=\x22currentColor\x22 aria-hidden=\x22true\x22><path fill-rule=\x22evenodd\x22 d=\x22M4.293 4.293a1 1 0 011.414 0L10 8.586l4.293-4.293a1 1 0 111.414 1.414L11.414 10l4.293 4.293a1 1 0 01-1.414 1.414L10 11.414l-4.293 4.293a1 1 0 01-1.414-1.414L8.586 10 4.293 5.707a1 1 0 010-1.414z\x22 clip-rule=\x22evenodd\x22/></svg></span>', 'warning': '<span class=\x22mt-0.5 grid h-7 w-7 shrink-0 place-items-center rounded-full bg-amber-500 text-white shadow-xs ring-4 ring-amber-100 dark:bg-amber-500 dark:ring-amber-900/40\x22><svg class=\x22h-4 w-4\x22 viewBox=\x220 0 20 20\x22 fill=\x22currentColor\x22 aria-hidden=\x22true\x22><path fill-rule=\x22evenodd\x22 d=\x22M8.485 2.495c.673-1.167 2.357-1.167 3.03 0l6.28 10.875c.673 1.167-.17 2.625-1.516 2.625H3.72c-1.347 0-2.189-1.458-1.515-2.625L8.485 2.495zM10 5a.75.75 0 01.75.75v3.5a.75.75 0 01-1.5 0v-3.5A.75.75 0 0110 5zm0 9a1 1 0 100-2 1 1 0 000 2z\x22 clip-rule=\x22evenodd\x22/></svg></span>', 'pending': '<span class=\x22mt-0.5 grid h-7 w-7 shrink-0 place-items-center rounded-full border-2 border-dashed border-gray-300 bg-white ring-4 ring-gray-100 dark:border-gray-600 dark:bg-gray-900 dark:ring-gray-800\x22></span>' })?.['declined'] }}

                                <div class="flex-1">
                                    <p class="text-sm font-medium text-gray-800 dark:text-white">
                                        {{ $t('admin::app.eu-withdrawal.view.timeline-declined') }}
    </p>

                                    <p class="mt-0.5 text-xs text-gray-600 dark:text-gray-400">
                                        <template v-if="$truthy($page.props.withdrawal?.declinedBy)">                                        {{ $t('admin::app.eu-withdrawal.view.timeline-declined-desc', { 'name': $page.props.withdrawal?.declinedBy?.name }) }}
    </template><template v-else>                                        {{ $t('admin::app.eu-withdrawal.view.timeline-declined-desc-system') }}
    </template>
    </p>

                                    <p class="mt-1 text-xs text-gray-500 dark:text-gray-500">
                                        {{ $page.props.withdrawal?.declined_at_formatted }}
                                    </p>

                                    <template v-if="$truthy($page.props.withdrawal?.declined_reason)">
    <div class="mt-2 rounded-md border border-red-100 bg-red-50 p-2.5 dark:border-red-900/40 dark:bg-red-900/20">
                                            <p class="text-xs font-medium uppercase tracking-wide text-red-700 dark:text-red-300">
                                                {{ $t('admin::app.eu-withdrawal.view.timeline-declined-reason-label') }}
    </p>

                                            <p class="mt-1 text-sm text-red-900 dark:text-red-200">{{ $page.props.withdrawal?.declined_reason }}</p>
                                        </div>
                                    </template>
    </div>
                            </template><template v-else-if="$truthy($page.props.withdrawal?.refunded_at)">                            {{ ({ 'done': '<span class=\x22mt-0.5 grid h-7 w-7 shrink-0 place-items-center rounded-full bg-emerald-500 text-white shadow-xs ring-4 ring-emerald-100 dark:bg-emerald-500 dark:ring-emerald-900/40\x22><svg class=\x22h-4 w-4\x22 viewBox=\x220 0 20 20\x22 fill=\x22currentColor\x22 aria-hidden=\x22true\x22><path fill-rule=\x22evenodd\x22 d=\x22M16.704 5.292a1 1 0 010 1.414l-7.999 8a1 1 0 01-1.413 0l-4-3.999a1 1 0 011.413-1.415L8 12.585l7.295-7.293a1 1 0 011.41 0z\x22 clip-rule=\x22evenodd\x22/></svg></span>', 'declined': '<span class=\x22mt-0.5 grid h-7 w-7 shrink-0 place-items-center rounded-full bg-red-500 text-white shadow-xs ring-4 ring-red-100 dark:bg-red-500 dark:ring-red-900/40\x22><svg class=\x22h-4 w-4\x22 viewBox=\x220 0 20 20\x22 fill=\x22currentColor\x22 aria-hidden=\x22true\x22><path fill-rule=\x22evenodd\x22 d=\x22M4.293 4.293a1 1 0 011.414 0L10 8.586l4.293-4.293a1 1 0 111.414 1.414L11.414 10l4.293 4.293a1 1 0 01-1.414 1.414L10 11.414l-4.293 4.293a1 1 0 01-1.414-1.414L8.586 10 4.293 5.707a1 1 0 010-1.414z\x22 clip-rule=\x22evenodd\x22/></svg></span>', 'warning': '<span class=\x22mt-0.5 grid h-7 w-7 shrink-0 place-items-center rounded-full bg-amber-500 text-white shadow-xs ring-4 ring-amber-100 dark:bg-amber-500 dark:ring-amber-900/40\x22><svg class=\x22h-4 w-4\x22 viewBox=\x220 0 20 20\x22 fill=\x22currentColor\x22 aria-hidden=\x22true\x22><path fill-rule=\x22evenodd\x22 d=\x22M8.485 2.495c.673-1.167 2.357-1.167 3.03 0l6.28 10.875c.673 1.167-.17 2.625-1.516 2.625H3.72c-1.347 0-2.189-1.458-1.515-2.625L8.485 2.495zM10 5a.75.75 0 01.75.75v3.5a.75.75 0 01-1.5 0v-3.5A.75.75 0 0110 5zm0 9a1 1 0 100-2 1 1 0 000 2z\x22 clip-rule=\x22evenodd\x22/></svg></span>', 'pending': '<span class=\x22mt-0.5 grid h-7 w-7 shrink-0 place-items-center rounded-full border-2 border-dashed border-gray-300 bg-white ring-4 ring-gray-100 dark:border-gray-600 dark:bg-gray-900 dark:ring-gray-800\x22></span>' })?.['done'] }}

                                <div class="flex-1">
                                    <p class="text-sm font-medium text-gray-800 dark:text-white">
                                        {{ $t('admin::app.eu-withdrawal.view.timeline-refunded') }}
    </p>

                                    <p class="mt-0.5 text-xs text-gray-600 dark:text-gray-400">
                                        <template v-if="$truthy($page.props.withdrawal?.refundedBy)">                                        {{ $t('admin::app.eu-withdrawal.view.timeline-refunded-desc', { 'name': $page.props.withdrawal?.refundedBy?.name }) }}
    </template><template v-else>                                        {{ $t('admin::app.eu-withdrawal.view.timeline-refunded-desc-system') }}
    </template>
    </p>

                                    <p class="mt-1 text-xs text-gray-500 dark:text-gray-500">
                                        {{ $page.props.withdrawal?.refunded_at_formatted }}
                                    </p>

                                    <template v-if="$truthy($page.props.withdrawal?.refund_note)">
    <div class="mt-2 rounded-md border border-emerald-100 bg-emerald-50 p-2.5 dark:border-emerald-900/40 dark:bg-emerald-900/20">
                                            <p class="text-xs font-medium uppercase tracking-wide text-emerald-700 dark:text-emerald-300">
                                                {{ $t('admin::app.eu-withdrawal.view.timeline-refunded-note-label') }}
    </p>

                                            <p class="mt-1 text-sm text-emerald-900 dark:text-emerald-200">{{ $page.props.withdrawal?.refund_note }}</p>
                                        </div>
                                    </template>
    </div>
                            </template><template v-else>                            {{ ({ 'done': '<span class=\x22mt-0.5 grid h-7 w-7 shrink-0 place-items-center rounded-full bg-emerald-500 text-white shadow-xs ring-4 ring-emerald-100 dark:bg-emerald-500 dark:ring-emerald-900/40\x22><svg class=\x22h-4 w-4\x22 viewBox=\x220 0 20 20\x22 fill=\x22currentColor\x22 aria-hidden=\x22true\x22><path fill-rule=\x22evenodd\x22 d=\x22M16.704 5.292a1 1 0 010 1.414l-7.999 8a1 1 0 01-1.413 0l-4-3.999a1 1 0 011.413-1.415L8 12.585l7.295-7.293a1 1 0 011.41 0z\x22 clip-rule=\x22evenodd\x22/></svg></span>', 'declined': '<span class=\x22mt-0.5 grid h-7 w-7 shrink-0 place-items-center rounded-full bg-red-500 text-white shadow-xs ring-4 ring-red-100 dark:bg-red-500 dark:ring-red-900/40\x22><svg class=\x22h-4 w-4\x22 viewBox=\x220 0 20 20\x22 fill=\x22currentColor\x22 aria-hidden=\x22true\x22><path fill-rule=\x22evenodd\x22 d=\x22M4.293 4.293a1 1 0 011.414 0L10 8.586l4.293-4.293a1 1 0 111.414 1.414L11.414 10l4.293 4.293a1 1 0 01-1.414 1.414L10 11.414l-4.293 4.293a1 1 0 01-1.414-1.414L8.586 10 4.293 5.707a1 1 0 010-1.414z\x22 clip-rule=\x22evenodd\x22/></svg></span>', 'warning': '<span class=\x22mt-0.5 grid h-7 w-7 shrink-0 place-items-center rounded-full bg-amber-500 text-white shadow-xs ring-4 ring-amber-100 dark:bg-amber-500 dark:ring-amber-900/40\x22><svg class=\x22h-4 w-4\x22 viewBox=\x220 0 20 20\x22 fill=\x22currentColor\x22 aria-hidden=\x22true\x22><path fill-rule=\x22evenodd\x22 d=\x22M8.485 2.495c.673-1.167 2.357-1.167 3.03 0l6.28 10.875c.673 1.167-.17 2.625-1.516 2.625H3.72c-1.347 0-2.189-1.458-1.515-2.625L8.485 2.495zM10 5a.75.75 0 01.75.75v3.5a.75.75 0 01-1.5 0v-3.5A.75.75 0 0110 5zm0 9a1 1 0 100-2 1 1 0 000 2z\x22 clip-rule=\x22evenodd\x22/></svg></span>', 'pending': '<span class=\x22mt-0.5 grid h-7 w-7 shrink-0 place-items-center rounded-full border-2 border-dashed border-gray-300 bg-white ring-4 ring-gray-100 dark:border-gray-600 dark:bg-gray-900 dark:ring-gray-800\x22></span>' })?.['pending'] }}

                                <div class="flex-1">
                                    <p class="text-sm font-medium text-gray-800 dark:text-white">
                                        {{ $t('admin::app.eu-withdrawal.view.timeline-resolution') }}
    </p>

                                    <p class="mt-0.5 text-xs text-gray-600 dark:text-gray-400">
                                        {{ $t('admin::app.eu-withdrawal.view.timeline-resolution-desc') }}
    </p>
                                </div>
                            </template>
    </li>

                        <template v-if="$truthy($page.props.withdrawal?.declined_at) || $truthy($page.props.withdrawal?.refunded_at)">
    <li class="flex gap-3 border-t border-slate-200 px-4 py-3 dark:border-gray-800">
                                <template v-if="$truthy($page.props.withdrawal?.final_confirmation_sent_at)">                                {{ ({ 'done': '<span class=\x22mt-0.5 grid h-7 w-7 shrink-0 place-items-center rounded-full bg-emerald-500 text-white shadow-xs ring-4 ring-emerald-100 dark:bg-emerald-500 dark:ring-emerald-900/40\x22><svg class=\x22h-4 w-4\x22 viewBox=\x220 0 20 20\x22 fill=\x22currentColor\x22 aria-hidden=\x22true\x22><path fill-rule=\x22evenodd\x22 d=\x22M16.704 5.292a1 1 0 010 1.414l-7.999 8a1 1 0 01-1.413 0l-4-3.999a1 1 0 011.413-1.415L8 12.585l7.295-7.293a1 1 0 011.41 0z\x22 clip-rule=\x22evenodd\x22/></svg></span>', 'declined': '<span class=\x22mt-0.5 grid h-7 w-7 shrink-0 place-items-center rounded-full bg-red-500 text-white shadow-xs ring-4 ring-red-100 dark:bg-red-500 dark:ring-red-900/40\x22><svg class=\x22h-4 w-4\x22 viewBox=\x220 0 20 20\x22 fill=\x22currentColor\x22 aria-hidden=\x22true\x22><path fill-rule=\x22evenodd\x22 d=\x22M4.293 4.293a1 1 0 011.414 0L10 8.586l4.293-4.293a1 1 0 111.414 1.414L11.414 10l4.293 4.293a1 1 0 01-1.414 1.414L10 11.414l-4.293 4.293a1 1 0 01-1.414-1.414L8.586 10 4.293 5.707a1 1 0 010-1.414z\x22 clip-rule=\x22evenodd\x22/></svg></span>', 'warning': '<span class=\x22mt-0.5 grid h-7 w-7 shrink-0 place-items-center rounded-full bg-amber-500 text-white shadow-xs ring-4 ring-amber-100 dark:bg-amber-500 dark:ring-amber-900/40\x22><svg class=\x22h-4 w-4\x22 viewBox=\x220 0 20 20\x22 fill=\x22currentColor\x22 aria-hidden=\x22true\x22><path fill-rule=\x22evenodd\x22 d=\x22M8.485 2.495c.673-1.167 2.357-1.167 3.03 0l6.28 10.875c.673 1.167-.17 2.625-1.516 2.625H3.72c-1.347 0-2.189-1.458-1.515-2.625L8.485 2.495zM10 5a.75.75 0 01.75.75v3.5a.75.75 0 01-1.5 0v-3.5A.75.75 0 0110 5zm0 9a1 1 0 100-2 1 1 0 000 2z\x22 clip-rule=\x22evenodd\x22/></svg></span>', 'pending': '<span class=\x22mt-0.5 grid h-7 w-7 shrink-0 place-items-center rounded-full border-2 border-dashed border-gray-300 bg-white ring-4 ring-gray-100 dark:border-gray-600 dark:bg-gray-900 dark:ring-gray-800\x22></span>' })?.['done'] }}
                                </template><template v-else>                                {{ ({ 'done': '<span class=\x22mt-0.5 grid h-7 w-7 shrink-0 place-items-center rounded-full bg-emerald-500 text-white shadow-xs ring-4 ring-emerald-100 dark:bg-emerald-500 dark:ring-emerald-900/40\x22><svg class=\x22h-4 w-4\x22 viewBox=\x220 0 20 20\x22 fill=\x22currentColor\x22 aria-hidden=\x22true\x22><path fill-rule=\x22evenodd\x22 d=\x22M16.704 5.292a1 1 0 010 1.414l-7.999 8a1 1 0 01-1.413 0l-4-3.999a1 1 0 011.413-1.415L8 12.585l7.295-7.293a1 1 0 011.41 0z\x22 clip-rule=\x22evenodd\x22/></svg></span>', 'declined': '<span class=\x22mt-0.5 grid h-7 w-7 shrink-0 place-items-center rounded-full bg-red-500 text-white shadow-xs ring-4 ring-red-100 dark:bg-red-500 dark:ring-red-900/40\x22><svg class=\x22h-4 w-4\x22 viewBox=\x220 0 20 20\x22 fill=\x22currentColor\x22 aria-hidden=\x22true\x22><path fill-rule=\x22evenodd\x22 d=\x22M4.293 4.293a1 1 0 011.414 0L10 8.586l4.293-4.293a1 1 0 111.414 1.414L11.414 10l4.293 4.293a1 1 0 01-1.414 1.414L10 11.414l-4.293 4.293a1 1 0 01-1.414-1.414L8.586 10 4.293 5.707a1 1 0 010-1.414z\x22 clip-rule=\x22evenodd\x22/></svg></span>', 'warning': '<span class=\x22mt-0.5 grid h-7 w-7 shrink-0 place-items-center rounded-full bg-amber-500 text-white shadow-xs ring-4 ring-amber-100 dark:bg-amber-500 dark:ring-amber-900/40\x22><svg class=\x22h-4 w-4\x22 viewBox=\x220 0 20 20\x22 fill=\x22currentColor\x22 aria-hidden=\x22true\x22><path fill-rule=\x22evenodd\x22 d=\x22M8.485 2.495c.673-1.167 2.357-1.167 3.03 0l6.28 10.875c.673 1.167-.17 2.625-1.516 2.625H3.72c-1.347 0-2.189-1.458-1.515-2.625L8.485 2.495zM10 5a.75.75 0 01.75.75v3.5a.75.75 0 01-1.5 0v-3.5A.75.75 0 0110 5zm0 9a1 1 0 100-2 1 1 0 000 2z\x22 clip-rule=\x22evenodd\x22/></svg></span>', 'pending': '<span class=\x22mt-0.5 grid h-7 w-7 shrink-0 place-items-center rounded-full border-2 border-dashed border-gray-300 bg-white ring-4 ring-gray-100 dark:border-gray-600 dark:bg-gray-900 dark:ring-gray-800\x22></span>' })?.['pending'] }}
                                </template>
                                <div class="flex-1">
                                    <p class="text-sm font-medium text-gray-800 dark:text-white">
                                        {{ $t('admin::app.eu-withdrawal.view.timeline-final-email') }}
    </p>

                                    <template v-if="$truthy($page.props.withdrawal?.final_confirmation_sent_at)">
    <p class="mt-0.5 text-xs text-gray-600 dark:text-gray-400">
                                            {{ $t('admin::app.eu-withdrawal.view.timeline-final-email-desc-sent') }}
    </p>

                                        <p class="mt-1 text-xs text-gray-500 dark:text-gray-500">
                                            {{ $page.props.withdrawal?.final_confirmation_sent_at_formatted }}
                                        </p>
                                    </template><template v-else>
    <p class="mt-0.5 text-xs text-gray-600 dark:text-gray-400">
                                            {{ $t('admin::app.eu-withdrawal.view.timeline-final-email-desc-pending') }}
    </p>
                                    </template>
    </div>
                            </li>
                        </template>
    </ol>
                </div>
            </div>

            <div class="flex w-full max-w-90 flex-col gap-2.5 max-xl:max-w-full">
                <div class="box-shadow rounded-sm bg-white dark:bg-gray-900">
                    <div class="flex justify-between p-4">
                        <p class="text-base font-semibold text-gray-800 dark:text-white">
                            {{ $t('admin::app.eu-withdrawal.view.actions') }}
    </p>
                    </div>

                    <div class="border-t border-slate-200 p-4 dark:border-gray-800">
                        <p class="text-xs leading-relaxed text-gray-500 dark:text-gray-400">
                            {{ $t('admin::app.eu-withdrawal.view.actions-note') }}
    </p>
                    </div>

                    <template v-if="$can('sales.eu_withdrawals.resend_confirmation')">
    <form
                            method="POST"
                            :action="$route('admin.sales.eu_withdrawals.resend_confirmation', $page.props.withdrawal?.id)"
                            ref="resendConfirmationForm"
                            class="border-t border-slate-200 p-4 dark:border-gray-800"
                        >
                            <input type="hidden" name="_token" :value="$csrf()" />
                            <button
                                type="button"
                                class="secondary-button w-full"
                                @click="$emitter.emit('open-confirm-modal', {
                                    message: `${$t((($truthy(($in($page.props.withdrawal?.status, ['refunded', 'declined']))) ? 'admin::app.eu-withdrawal.view.send-final-confirmation-confirm-msg' : 'admin::app.eu-withdrawal.view.resend-confirmation-confirm-msg')))}`,
                                    agree: () => $refs['resendConfirmationForm'].submit(),
                                })"
                            >
                                {{ $t((($truthy(($in($page.props.withdrawal?.status, ['refunded', 'declined']))) ? 'admin::app.eu-withdrawal.view.send-final-confirmation' : 'admin::app.eu-withdrawal.view.resend-confirmation'))) }}
    </button>
                        </form>
                    </template>
                    <template v-if="$can('sales.eu_withdrawals.mark_refunded')">
    <form
                            method="POST"
                            :action="$route('admin.sales.eu_withdrawals.mark_refunded', $page.props.withdrawal?.id)"
                            ref="markRefundedForm"
                            class="grid gap-2 border-t border-slate-200 p-4 dark:border-gray-800"
                        >
                            <input type="hidden" name="_token" :value="$csrf()" />
                            <label class="text-sm font-medium text-gray-700 dark:text-gray-200">
                                {{ $t('admin::app.eu-withdrawal.view.refund-note-label') }}
    </label>

                            <input
                                type="text"
                                name="refund_note"
                                maxlength="500"
                                :placeholder="$t('admin::app.eu-withdrawal.view.refund-note-placeholder')"
                                class="w-full rounded-lg border bg-white px-3 py-2 text-sm text-gray-700 transition-all hover:border-gray-400 focus:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300"
                            >

                            <button
                                type="button"
                                :class="($page.props.withdrawal?.status == 'refunded' ? 'w-full secondary-button' : 'w-full primary-button')"                            @click="$emitter.emit('open-confirm-modal', {
                                    message: `${$t('admin::app.eu-withdrawal.view.mark-refunded-confirm-msg')}`,
                                    agree: () => $refs['markRefundedForm'].submit(),
                                })"
                            >
                                {{ $t('admin::app.eu-withdrawal.view.mark-refunded') }}
    </button>
                        </form>
                    </template>
                    <template v-if="$can('sales.eu_withdrawals.decline')">
    <form
                            method="POST"
                            :action="$route('admin.sales.eu_withdrawals.decline', $page.props.withdrawal?.id)"
                            ref="declineForm"
                            class="grid gap-2 border-t border-slate-200 p-4 dark:border-gray-800"
                        >
                            <input type="hidden" name="_token" :value="$csrf()" />
                            <label class="text-sm font-medium text-gray-700 dark:text-gray-200">
                                {{ $t('admin::app.eu-withdrawal.view.decline-reason-label') }}
    </label>

                            <input
                                type="text"
                                name="declined_reason"
                                ref="declineReasonInput"
                                maxlength="500"
                                required
                                :placeholder="$t('admin::app.eu-withdrawal.view.decline-reason-placeholder')"
                                class="w-full rounded-lg border bg-white px-3 py-2 text-sm text-gray-700 transition-all hover:border-gray-400 focus:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300"
                            >

                            <button
                                type="button"
                                class="secondary-button w-full border-red-200! text-red-700! hover:bg-red-50! dark:text-red-300! dark:hover:bg-red-900/30!"
                                @click="() => {
                                    if (! $refs['declineReasonInput'].value.trim()) {
                                        $refs['declineReasonInput'].focus();
                                        return;
                                    }
                                    $emitter.emit('open-confirm-modal', {
                                        message: `${$t('admin::app.eu-withdrawal.view.decline-confirm-msg')}`,
                                        agree: () => $refs['declineForm'].submit(),
                                    });
                                }"
                            >
                                {{ $t('admin::app.eu-withdrawal.view.decline') }}
    </button>
                        </form>
                    </template>
    </div>
            </div>
        </div>
</template>
