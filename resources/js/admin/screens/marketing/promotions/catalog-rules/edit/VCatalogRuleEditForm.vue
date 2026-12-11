<!-- `v-catalog-rule-edit-form`, ported from resources/views/admin/marketing/promotions/catalog-rules/edit.html -->
<script>
import { defineComponent } from 'vue'
import { $int, $old, $props, $truthy } from '@admin/runtime'
import VCatalogRuleConditionItem from './VCatalogRuleConditionItem.vue'

export default defineComponent({
    name: 'VCatalogRuleEditForm',
    components: { VCatalogRuleConditionItem },

    data() {
        return {
            conditionType: ($int(($truthy($old('condition_type')) ? $old('condition_type') : $props().catalogRule?.condition_type))),

            conditions: (($truthy($props().catalogRule?.conditions) ? $props().catalogRule?.conditions : []))                    }
    },

    methods: {
        addCondition() {
            this.conditions.push({
                'attribute': '',
                'operator': '==',
                'value': '',
            });
        },

        removeCondition(condition) {
            let index = this.conditions.indexOf(condition)

            this.conditions.splice(index, 1)
        },

        onSubmit(e) {
            this.$root.onSubmit(e)
        },

        redirectBack(fallbackUrl) {
            this.$root.redirectBack(fallbackUrl)
        }
    }
})
</script>

<template>
                <div class="mt-3.5 flex gap-2.5 max-xl:flex-wrap">
                    <div class="flex flex-1 flex-col gap-2 max-xl:flex-auto">

                        <!-- General Form -->
                        <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                            <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                                {{ $t('admin::app.marketing.promotions.catalog-rules.edit.general') }}
    </p>

                            <!-- Name -->
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.marketing.promotions.catalog-rules.edit.name') }}
    </FormLabel>
                                <FormControl type="text" id="name" name="name" rules="required" :value="($old('name') ?? $page.props.catalogRule?.name)" :label="$t('admin::app.marketing.promotions.catalog-rules.edit.name')" :placeholder="$t('admin::app.marketing.promotions.catalog-rules.edit.name')" />
                                <FormError control-name="name" />
    </FormField>
                            <!-- Description -->
                            <FormField class="mb-0!">
                                <FormLabel>
                                    {{ $t('admin::app.marketing.promotions.catalog-rules.edit.description') }}
    </FormLabel>
                                <FormControl type="textarea" class="text-gray-600 dark:text-gray-300" id="description" name="description" :value="($old('description') ?? $page.props.catalogRule?.description)" :label="$t('admin::app.marketing.promotions.catalog-rules.edit.description')" :placeholder="$t('admin::app.marketing.promotions.catalog-rules.edit.description')" />
                                <FormError control-name="description" />
    </FormField>
    </div>

                        <!-- Conditions -->
                        <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                            <div class="flex items-center justify-between gap-4">
                                <p class="text-base font-semibold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.marketing.promotions.catalog-rules.edit.conditions') }}
    </p>

                                <!-- Condition Type -->
                                <FormField class="mb-0!">
                                    <FormControl type="select" class="text-gray-400 ltr:pr-10 rtl:pl-10 dark:border-gray-800" id="condition_type" name="condition_type" v-model="conditionType" :label="$t('admin::app.marketing.promotions.catalog-rules.condition-type')" :placeholder="$t('admin::app.marketing.promotions.catalog-rules.condition-type')">
                                        <option value="1">
                                            {{ $t('admin::app.marketing.promotions.catalog-rules.edit.all-conditions-true') }}
    </option>

                                        <option value="2">
                                            {{ $t('admin::app.marketing.promotions.catalog-rules.edit.any-conditions-true') }}
    </option>
                                    </FormControl>
                                    <FormError control-name="condition_type" />
    </FormField>
    </div>

                            <v-catalog-rule-condition-item
                                v-for='(condition, index) in conditions'
                                :condition="condition"
                                :key="index"
                                :index="index"
                                @onRemoveCondition="removeCondition($event)"
                             />

                            <div
                                class="secondary-button mt-4 max-w-max"
                                @click="addCondition"
                            >
                                {{ $t('admin::app.marketing.promotions.catalog-rules.edit.add-condition') }}
    </div>

                        </div>

                        <!-- Actions -->
                        <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                            <div class="grid gap-1.5">
                                <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.marketing.promotions.catalog-rules.edit.actions') }}
    </p>

                                <div class="flex gap-4 max-sm:flex-wrap">
                                    <div class="w-full">

                                        <!-- Action Type -->
                                        <FormField>
                                            <FormLabel class="required">
                                                {{ $t('admin::app.marketing.promotions.catalog-rules.edit.action-type') }}
    </FormLabel>
                                            <FormControl type="select" class="h-9.75" id="action_type" name="action_type" rules="required" :value="($old('action_type') ?? (($old('action_type') ?? $page.props.catalogRule?.action_type)))" :label="$t('admin::app.marketing.promotions.catalog-rules.edit.action-type')">
                                                <option
                                                    value="by_percent"
                                                    v-bind="$attrString(((($old('action_type') ?? $page.props.catalogRule?.action_type)) == 'by_percent' ? 'selected' : ''))"
                                                >
                                                    {{ $t('admin::app.marketing.promotions.catalog-rules.edit.percentage-product-price') }}
    </option>

                                                <option
                                                    value="by_fixed"
                                                    v-bind="$attrString(((($old('action_type') ?? $page.props.catalogRule?.action_type)) == 'by_fixed' ? 'selected' : ''))"
                                                >
                                                    {{ $t('admin::app.marketing.promotions.catalog-rules.edit.fixed-amount') }}
    </option>
                                            </FormControl>
                                            <FormError control-name="action_type" />
    </FormField>
    </div>

                                    <!-- Discount Amount -->
                                    <FormField class="w-full">
                                        <FormLabel class="required">
                                            {{ $t('admin::app.marketing.promotions.catalog-rules.edit.discount-amount') }}
    </FormLabel>
                                        <FormControl type="text" id="discount_amount" name="discount_amount" rules="required" :value="($old('discount_amount') ?? $page.props.catalogRule?.discount_amount)" :label="$t('admin::app.marketing.promotions.catalog-rules.edit.discount-amount')" :placeholder="$t('admin::app.marketing.promotions.catalog-rules.edit.discount-amount')" />
                                        <FormError control-name="discount_amount" />
    </FormField>

                                    <!-- End Other Rules -->
                                    <FormField class="w-full">
                                        <FormLabel>
                                            {{ $t('admin::app.marketing.promotions.catalog-rules.edit.end-other-rules') }}
    </FormLabel>
                                        <FormControl type="select" class="h-9.75" id="end_other_rules" name="end_other_rules" :value="$int(($old('end_other_rules') ?? (($old('end_other_rules') ?? $page.props.catalogRule?.end_other_rules))))" :label="$t('admin::app.marketing.promotions.catalog-rules.edit.end-other-rules')">
                                            <option
                                                value="0"
                                                v-bind="$attrString((!$truthy((($old('end_other_rules') ?? $page.props.catalogRule?.end_other_rules))) ? 'selected' : ''))"
                                            >
                                                {{ $t('admin::app.marketing.promotions.catalog-rules.edit.no') }}
    </option>

                                            <option
                                                value="1"
                                                v-bind="$attrString(($truthy((($old('end_other_rules') ?? $page.props.catalogRule?.end_other_rules))) ? 'selected' : ''))"
                                            >
                                                {{ $t('admin::app.marketing.promotions.catalog-rules.edit.yes') }}
    </option>
                                        </FormControl>
                                        <FormError control-name="end_other_rules" />
    </FormField>
    </div>
                            </div>
                        </div>

                    </div>

                    <!-- Right sub components -->
                    <div class="flex w-90 max-w-full flex-col gap-2 max-sm:w-full">

                        <!-- Settings -->
                        <Accordion><template #header>
                                <div class="flex items-center justify-between">
                                    <p class="p-2.5 text-base font-semibold text-gray-800 dark:text-white">
                                        {{ $t('admin::app.marketing.promotions.catalog-rules.edit.settings') }}
    </p>
                                </div>
                            </template><template #content>
                                <!-- Sort Order -->
                                <FormField>
                                    <FormLabel>
                                        {{ $t('admin::app.marketing.promotions.catalog-rules.edit.priority') }}
    </FormLabel>
                                    <FormControl type="text" id="sort_order" name="sort_order" :value="($old('sort_order') ?? $page.props.catalogRule?.sort_order)" :label="$t('admin::app.marketing.promotions.catalog-rules.edit.priority')" :placeholder="$t('admin::app.marketing.promotions.catalog-rules.edit.priority')" />
                                    <FormError control-name="sort_order" />
    </FormField>
                                <!--Channels-->
                                <div class="mb-4">
                                    <FormLabel class="required">
                                        {{ $t('admin::app.marketing.promotions.catalog-rules.edit.channels') }}
    </FormLabel>

                                    <template v-for="(channel, idx1) in $values($core.getAllChannels())" :key="idx1">
    <FormField class="mb-2! flex items-center gap-2.5">
                                            <FormControl type="checkbox" :id="$cat('channel_', '_', channel?.id)" name="channels[]" rules="required" :value="channel?.id" :for="$cat('channel_', '_', channel?.id)" :label="$t('admin::app.marketing.promotions.catalog-rules.edit.channels')" :checked="$in(channel?.id, (($truthy($old('channels')) ? $old('channels') : $list($map($page.props.catalogRule?.channels, { attribute: 'id' })))))" />
                                            <label
                                                class="cursor-pointer text-xs font-medium text-gray-600 dark:text-gray-300"
                                                :for="$cat('channel_', '_', channel?.id)"

                                            >
                                                {{ $core.getChannelName(channel) }}
                                            </label>
                                        </FormField>
    </template>
                                    <FormError control-name="channels[]" />
    </div>

                                <!-- Customer Groups -->
                                <div class="mb-4">
                                    <FormLabel class="required">
                                        {{ $t('admin::app.marketing.promotions.catalog-rules.edit.customer-groups') }}
    </FormLabel>

                                    <template v-for="(customerGroup, idx1) in $iter($page.props.customerGroups)" :key="idx1">
    <FormField class="mb-2! flex items-center gap-2.5">
                                            <FormControl type="checkbox" :id="$cat('customer_group_', '_', customerGroup?.id)" name="customer_groups[]" rules="required" :value="customerGroup?.id" :for="$cat('customer_group_', '_', customerGroup?.id)" :label="$t('admin::app.marketing.promotions.catalog-rules.edit.customer-groups')" :checked="$in(customerGroup?.id, (($truthy($old('customer_groups')) ? $old('customer_groups') : $list($map($page.props.catalogRule?.customer_groups, { attribute: 'id' })))))" />
                                            <label
                                                class="cursor-pointer text-xs font-medium text-gray-600 dark:text-gray-300"
                                                :for="$cat('customer_group_', '_', customerGroup?.id)"

                                            >
                                                {{ customerGroup?.name }}
                                            </label>
                                        </FormField>
    </template>
                                    <FormError control-name="customer_groups[]" />
    </div>

                                <!-- Status -->
                                <FormField class="mb-0!">
                                    <FormLabel>
                                        {{ $t('admin::app.marketing.promotions.catalog-rules.edit.status') }}
    </FormLabel>
                                    <FormControl type="hidden" name="status" value="0" />
                                    <FormControl type="switch" name="status" value="1" :label="$t('admin::app.marketing.promotions.catalog-rules.edit.status')" :checked="$truthy($page.props.catalogRule?.status)" />
                                    <FormError control-name="status" />
    </FormField>
    </template>

                        </Accordion>

                        <!-- Marketing Time -->
                        <Accordion><template #header>
                                <div class="flex items-center justify-between">
                                    <p class="p-2.5 text-base font-semibold text-gray-800 dark:text-white">
                                        {{ $t('admin::app.marketing.promotions.catalog-rules.edit.marketing-time') }}
    </p>
                                </div>
                            </template><template #content>
                                <div class="flex gap-4">
                                    <!-- Start From -->
                                    <FormField class="mb-0!">
                                        <FormLabel>
                                            {{ $t('admin::app.marketing.promotions.catalog-rules.edit.from') }}
    </FormLabel>
                                        <FormControl type="date" id="starts_from" name="starts_from" :value="((($old('starts_from') ?? $page.props.catalogRule?.starts_from) !== undefined) && !(($old('starts_from') ?? $page.props.catalogRule?.starts_from) == null) ? ($old('starts_from') ?? $page.props.catalogRule?.starts_from) : null)" :label="$t('admin::app.marketing.promotions.catalog-rules.edit.from')" :placeholder="$t('admin::app.marketing.promotions.catalog-rules.edit.from')" />
                                        <FormError control-name="starts_from" />
    </FormField>
                                    <!-- Ends Till -->
                                    <FormField class="mb-0!">
                                        <FormLabel>
                                            {{ $t('admin::app.marketing.promotions.catalog-rules.edit.to') }}
    </FormLabel>
                                        <FormControl type="date" id="ends_till" name="ends_till" :value="((($old('ends_till') ?? $page.props.catalogRule?.ends_till) !== undefined) && !(($old('ends_till') ?? $page.props.catalogRule?.ends_till) == null) ? ($old('ends_till') ?? $page.props.catalogRule?.ends_till) : null)" :label="$t('admin::app.marketing.promotions.catalog-rules.edit.to')" :placeholder="$t('admin::app.marketing.promotions.catalog-rules.edit.to')" />
                                        <FormError control-name="ends_till" />
    </FormField>
    </div>
                            </template>

                        </Accordion>

                    </div>
                </div>
</template>
