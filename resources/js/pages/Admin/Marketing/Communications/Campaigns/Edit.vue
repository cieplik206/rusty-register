<!-- Ported from resources/views/admin/marketing/communications/campaigns/edit.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
</script>

<template>
    <Head :title="$t('admin::app.marketing.communications.campaigns.edit.title')" />

        <!-- Input Form -->
        <AdminForm :action="$route('admin.marketing.communications.campaigns.update', $page.props.campaign?.id)" method="PUT" v-slot="{ meta, errors, setValues, setFieldError }">

            <div class="flex items-center justify-between">
                <p class="text-xl font-bold text-gray-800 dark:text-white">
                    {{ $t('admin::app.marketing.communications.campaigns.edit.title') }}
    </p>

                <div class="flex items-center gap-x-2.5">
                    <!-- Back Button -->
                    <a
                        :href="$route('admin.marketing.communications.campaigns.index')"
                        class="transparent-button hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800"
                    >
                        {{ $t('admin::app.marketing.communications.campaigns.edit.back-btn') }}
    </a>

                    <!-- Save Button -->
                    <button
                        type="submit"
                        class="primary-button"
                    >
                        {{ $t('admin::app.marketing.communications.campaigns.edit.save-btn') }}
    </button>
                </div>
            </div>

            <!-- Information -->
            <div class="mb-2 mt-7 flex gap-2.5">
                <!-- Left Section -->
                <div class="flex flex-1 flex-col gap-2 max-xl:flex-auto">

                    <!-- General Section -->
                    <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                        <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                            {{ $t('admin::app.marketing.communications.campaigns.edit.general') }}
    </p>

                        <div class="mb-2.5">
                            <!-- Name -->
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.marketing.communications.campaigns.edit.name') }}
    </FormLabel>
                                <FormControl type="text" name="name" rules="required" :value="($truthy($old('name')) ? $old('name') : $page.props.campaign?.name)" :label="$t('admin::app.marketing.communications.campaigns.edit.name')" :placeholder="$t('admin::app.marketing.communications.campaigns.edit.name')" />
                                <FormError control-name="name" />
    </FormField>
                            <!-- Subject -->
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.marketing.communications.campaigns.edit.subject') }}
    </FormLabel>
                                <FormControl type="text" name="subject" rules="required" :value="($truthy($old('subject')) ? $old('subject') : $page.props.campaign?.subject)" :label="$t('admin::app.marketing.communications.campaigns.edit.subject')" :placeholder="$t('admin::app.marketing.communications.campaigns.edit.subject')" />
                                <FormError control-name="subject" />
    </FormField>
                             <!-- Event -->
                             <FormField>
                                 <FormLabel class="required">
                                    {{ $t('admin::app.marketing.communications.campaigns.edit.event') }}
    </FormLabel>

                                <FormControl type="select" class="cursor-pointer" name="marketing_event_id" :value="(($truthy($old('marketing_event_id')) ? $old('marketing_event_id') : $page.props.campaign?.marketing_event_id))" rules="required" :label="$t('admin::app.marketing.communications.campaigns.edit.event')">
                                    <template v-for="(event, idx1) in $iter($page.props.events)" :key="idx1">
    <option
                                            :value="event?.id"
                                            v-bind="$attrString(((($truthy($old('marketing_event_id')) ? $old('marketing_event_id') : $page.props.campaign?.marketing_event_id)) == event?.id ? 'selected' : ''))"

                                        >
                                            {{ event?.name }}
                                        </option>
                                    </template>
    </FormControl>
                                <FormError control-name="marketing_event_id" />
    </FormField>
                            <!-- Email Template -->
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.marketing.communications.campaigns.edit.email-template') }}
    </FormLabel>

                                <FormControl type="select" class="cursor-pointer" name="marketing_template_id" rules="required" :value="(($truthy($old('marketing_template_id')) ? $old('marketing_template_id') : $page.props.campaign?.marketing_template_id))" :label="$t('admin::app.marketing.communications.campaigns.edit.email-template')">
                                    <template v-for="(template, idx1) in $values($page.props.templates)" :key="idx1">
    <option
                                            :value="template?.id"
                                            v-bind="$attrString(((($truthy($old('marketing_template_id')) ? $old('marketing_template_id') : $page.props.campaign?.marketing_template_id)) == template?.id ? 'selected' : ''))"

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
                                    {{ $t('admin::app.marketing.communications.campaigns.edit.channel') }}
    </FormLabel>

                                <FormControl type="select" class="mb-1 cursor-pointer" name="channel_id" rules="required" :value="(($truthy($old('channel_id')) ? $old('channel_id') : $page.props.campaign?.channel_id))" :label="$t('admin::app.marketing.communications.campaigns.edit.channel')">
                                    <template v-for="(channel, idx1) in $iter($page.props.channels)" :key="idx1">
    <option
                                            :value="channel?.id"
                                            v-bind="$attrString(((($truthy($old('channel_id')) ? $old('channel_id') : $page.props.campaign?.channel_id)) == channel?.id ? 'selected' : ''))"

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
                                    {{ $t('admin::app.marketing.communications.campaigns.edit.customer-group') }}
    </FormLabel>

                                <FormControl type="select" class="mb-1 cursor-pointer" name="customer_group_id" rules="required" :value="$page.props.campaign?.customer_group_id" :label="$t('admin::app.marketing.communications.campaigns.edit.customer-group')">
                                    <template v-for="(customerGroup, idx1) in $iter($page.props.customerGroups)" :key="idx1">
    <option
                                            :value="customerGroup?.id"
                                            v-bind="$attrString(((($truthy($old('customer_group_id')) ? $old('customer_group_id') : $page.props.campaign?.customer_group_id)) == customerGroup?.id ? 'selected' : ''))"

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
                                    {{ $t('admin::app.marketing.communications.campaigns.edit.status') }}
    </FormLabel>

                                <FormControl type="hidden" name="status" :value="0" />
                                <FormControl type="switch" name="status" :value="1" :checked="$truthy((($truthy($old('status')) ? $old('status') : $page.props.campaign?.status)))" :label="$t('admin::app.marketing.communications.campaigns.edit.status')" />
                                <FormError control-name="status" />
    </FormField>
    </template>

                    </Accordion>

                </div>
            </div>

        </AdminForm>
</template>
