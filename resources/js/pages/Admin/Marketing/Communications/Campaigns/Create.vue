<!-- Ported from resources/views/admin/marketing/communications/campaigns/create.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
</script>

<template>
    <Head :title="$t('admin::app.marketing.communications.campaigns.create.title')" />

        <!-- Input Form -->
        <AdminForm :action="$route('admin.marketing.communications.campaigns.store')" v-slot="{ meta, errors, setValues, setFieldError }">

            <div class="flex items-center justify-between">
                <p class="text-xl font-bold text-gray-800 dark:text-white">
                    {{ $t('admin::app.marketing.communications.campaigns.create.title') }}
    </p>

                <div class="flex items-center gap-x-2.5">
                    <!-- Back Button -->
                    <a
                        :href="$route('admin.marketing.communications.campaigns.index')"
                        class="transparent-button hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800"
                    >
                        {{ $t('admin::app.marketing.communications.campaigns.create.back-btn') }}
    </a>

                    <!-- Save Button -->
                    <button
                        type="submit"
                        class="primary-button"
                    >
                        {{ $t('admin::app.marketing.communications.campaigns.create.save-btn') }}
    </button>
                </div>
            </div>
            <!-- Information -->
            <div class="mt-3.5 flex gap-2.5 max-xl:flex-wrap">
                <!-- Left Section -->
                <div class="flex flex-1 flex-col gap-2 max-xl:flex-auto">

                    <!-- General Section -->
                    <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                        <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                            {{ $t('admin::app.marketing.communications.campaigns.create.general') }}
    </p>

                        <div class="mb-2.5">
                            <!-- Name -->
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.marketing.communications.campaigns.create.name') }}
    </FormLabel>
                                <FormControl type="text" name="name" rules="required" :value="$old('name')" :label="$t('admin::app.marketing.communications.campaigns.create.name')" :placeholder="$t('admin::app.marketing.communications.campaigns.create.name')" />
                                <FormError control-name="name" />
    </FormField>
                            <!-- Subject -->
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.marketing.communications.campaigns.create.subject') }}
    </FormLabel>
                                <FormControl type="text" name="subject" rules="required" :value="$old('subject')" :label="$t('admin::app.marketing.communications.campaigns.create.subject')" :placeholder="$t('admin::app.marketing.communications.campaigns.create.subject')" />
                                <FormError control-name="subject" />
    </FormField>
                             <!-- Event -->
                             <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.marketing.communications.campaigns.create.event') }}
    </FormLabel>
                                <FormControl type="select" class="cursor-pointer" name="marketing_event_id" rules="required" :value="$old('marketing_event_id')" :label="$t('admin::app.marketing.communications.campaigns.create.event')">
                                    <!-- Default Option -->
                                    <option value="">
                                        {{ $t('admin::app.marketing.communications.campaigns.create.select-event') }}
    </option>

                                    <template v-for="(event, idx1) in $iter($page.props.events)" :key="idx1">
    <option
                                            :value="event?.id"
                                            v-bind="$attrString(($old('marketing_event_id') == event?.id ? 'selected' : ''))"

                                        >
                                            {{ event?.name }}
                                        </option>
                                    </template>
    </FormControl>
                                <FormError control-name="marketing_event_id" />
    </FormField>
                            <!-- Email Template -->
                            <FormField class="mb-0!">
                                <FormLabel class="required">
                                    {{ $t('admin::app.marketing.communications.campaigns.create.email-template') }}
    </FormLabel>
                                <FormControl type="select" name="marketing_template_id" rules="required" class="cursor-pointer" :value="$old('marketing_template_id')" :label="$t('admin::app.marketing.communications.campaigns.create.email-template')">
                                    <!-- Default Option -->
                                    <option value="">
                                        {{ $t('admin::app.marketing.communications.campaigns.create.select-template') }}
    </option>

                                    <template v-for="(template, idx1) in $values($page.props.templates)" :key="idx1">
    <option
                                            :value="template?.id"
                                            v-bind="$attrString(($old('marketing_template_id') == template?.id ? 'selected' : ''))"

                                        >
                                            {{ template?.name }}
                                        </option>
                                    </template>
    </FormControl>
                                <FormError control-name="marketing_template_id" />
    </FormField>
    </div>
                    </div>

                </div>

                <!-- Right Section -->
                <div class="flex w-90 max-w-full flex-col gap-2 max-md:w-full">

                    <!-- Setting -->
                    <Accordion><template #header>
                            <p class="p-2.5 text-base font-semibold text-gray-800 dark:text-white">
                                {{ $t('admin::app.marketing.communications.campaigns.create.setting') }}
    </p>
                        </template><template #content>
                            <!-- Channel -->
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.marketing.communications.campaigns.create.channel') }}
    </FormLabel>
                                <FormControl type="select" class="cursor-pointer" name="channel_id" rules="required" :value="$old('channel_id')" :label="$t('admin::app.marketing.communications.campaigns.create.channel')">
                                    <!-- Default Option -->
                                    <option value="">
                                        {{ $t('admin::app.marketing.communications.campaigns.create.select-channel') }}
    </option>

                                    <template v-for="(channel, idx1) in $iter($page.props.channels)" :key="idx1">
    <option
                                            :value="channel?.id"
                                            v-bind="$attrString(($old('channel_id') == channel?.id ? 'selected' : ''))"

                                        >
                                            {{ $core.getChannelName(channel) }}
                                        </option>
                                    </template>
    </FormControl>
                                <FormError control-name="channel_id" />
    </FormField>
                            <!-- Customer Group -->
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.marketing.communications.campaigns.create.customer-group') }}
    </FormLabel>
                                <FormControl type="select" class="cursor-pointer" name="customer_group_id" rules="required" :value="$old('customer_group_id')" :label="$t('admin::app.marketing.communications.campaigns.create.customer-group')">
                                    <!-- Default Option -->
                                    <option value="">
                                        {{ $t('admin::app.marketing.communications.campaigns.create.select-group') }}
    </option>

                                    <template v-for="(customerGroup, idx1) in $iter($page.props.customerGroups)" :key="idx1">
    <option
                                            :value="customerGroup?.id"
                                            v-bind="$attrString(($old('customer_group_id') == customerGroup?.id ? 'selected' : ''))"

                                        >
                                            {{ customerGroup?.name }}
                                        </option>
                                    </template>
    </FormControl>
                                <FormError control-name="customer_group_id" />
    </FormField>
                             <!-- Status -->
                             <FormField class="mb-0!">
                                <FormLabel>
                                    {{ $t('admin::app.marketing.communications.campaigns.create.status') }}
    </FormLabel>
                                <FormControl type="switch" class="cursor-pointer" name="status" value="1" :label="$t('admin::app.marketing.communications.campaigns.create.status')" />
                                <FormError control-name="status" />
    </FormField>
    </template>

                    </Accordion>

                </div>
            </div>

        </AdminForm>
</template>
