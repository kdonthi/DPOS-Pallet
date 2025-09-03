use crate::mock::AccountId;
use crate::{mock::*, *};
use frame_support::{assert_err, assert_ok};
use frame_support::__private::metadata::RuntimeMetadata;
// Test for adding validator
// Test for adding delegate
// 			releaseing stake
// Test for validator voting for delegate
// Test for checking rewards after it (what do rewards look like?)

// Test for whole flow

#[test]
fn add_validator() {
	new_test_ext().execute_with(|| {
		// Go past genesis block so events get deposited
		System::set_block_number(1);

		for i in 0..MaxValidators::get() {
			assert_ok!(Dpos::register_validator(RuntimeOrigin::signed(
				i as AccountId
			)));
		}

		assert!(Dpos::register_validator(RuntimeOrigin::signed(MaxValidators::get() as AccountId)).is_err());
		// cannot
	});
}

#[test]
fn add_delegator() {
	new_test_ext().execute_with(|| {
		// Go past genesis block so events get deposited
		System::set_block_number(1);

		for i in 0..10 {
			assert_ok!(Dpos::register_validator(RuntimeOrigin::signed(
				i
			)));
		}

		assert!(Dpos::register_validator(RuntimeOrigin::signed(10)).is_err());
		// cannot
	});
}
